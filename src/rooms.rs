//! Ephemeral one-to-one matching.
//!
//! Two browsers that arrive at the room are paired at random. Messages live
//! only in this process: nothing is written to disk, and every buffer is
//! dropped as soon as the pair parts. A random cookie is the only identity,
//! used solely to find someone's own messages and to count a live connection.

use std::{
    collections::{HashMap, VecDeque},
    sync::Mutex,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use axum::http::HeaderMap;
use serde::Serialize;

use crate::auth::new_token;

const COOKIE: &str = "tt_sid";
/// A partner is considered gone after this much silence. Browsers poll every
/// ~1.2s in the foreground, and a `pagehide` beacon ends the room immediately.
const PEER_TIMEOUT: Duration = Duration::from_secs(20);
/// Waiting peers and idle rooms are quietly reclaimed after this long.
const IDLE_TIMEOUT: Duration = Duration::from_secs(180);
const MAX_MESSAGES: usize = 200;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RelayMessage {
    pub id: u64,
    pub body: String,
    pub country: String,
    pub mine: bool,
    pub system: bool,
    pub at: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PeerInfo {
    pub country: String,
}

/// The complete view a client needs after any poll or action.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RoomState {
    /// `searching` while waiting, `matched` once paired.
    pub status: &'static str,
    pub room_id: Option<String>,
    pub partner: Option<PeerInfo>,
    pub messages: Vec<RelayMessage>,
    /// One-shot note: `stranger_left`, `left`, or `new_match`.
    pub notice: Option<String>,
    /// People waiting for a partner right now (including you).
    pub waiting: usize,
}

struct StoredMessage {
    id: u64,
    from: usize,
    body: String,
    at: i64,
    system: bool,
}

struct Waiting {
    sid: String,
    country: String,
    since: Instant,
}

struct Room {
    id: String,
    peers: [String; 2],
    countries: [String; 2],
    messages: Vec<StoredMessage>,
    last_seen: [Instant; 2],
}

impl Room {
    fn index_of(&self, sid: &str) -> Option<usize> {
        self.peers.iter().position(|peer| peer == sid)
    }

    fn render(&self, index: usize, after: u64, notice: Option<String>) -> RoomState {
        let other = 1 - index;
        let messages = self
            .messages
            .iter()
            .filter(|message| message.id > after)
            .take(100)
            .map(|message| RelayMessage {
                id: message.id,
                body: message.body.clone(),
                country: self.countries[message.from].clone(),
                mine: message.from == index,
                system: message.system,
                at: message.at,
            })
            .collect();
        RoomState {
            status: "matched",
            room_id: Some(self.id.clone()),
            partner: Some(PeerInfo {
                country: self.countries[other].clone(),
            }),
            messages,
            notice,
            waiting: 0,
        }
    }
}

#[derive(Default)]
struct Inner {
    queue: VecDeque<Waiting>,
    rooms: HashMap<String, Room>,
    peer_room: HashMap<String, String>,
    notices: HashMap<String, String>,
    last_partner: HashMap<String, String>,
    next_message_id: u64,
    room_seq: u64,
}

pub struct Rooms {
    inner: Mutex<Inner>,
}

impl Default for Rooms {
    fn default() -> Self {
        Self::new()
    }
}

impl Rooms {
    pub fn new() -> Self {
        Self {
            inner: Mutex::new(Inner::default()),
        }
    }

    /// Returns the caller's anonymous session id and a cookie value when a
    /// new one had to be minted.
    pub fn session(&self, headers: &HeaderMap) -> (String, Option<String>) {
        if let Some(id) = header_cookie(headers, COOKIE) {
            return (id, None);
        }
        let id = new_token();
        (id.clone(), Some(id))
    }

    /// Poll for a partner and new messages. Also registers/enqueues a first
    /// visit, which is what makes matching happen without a landing page.
    pub fn enter(&self, sid: &str, country: &str, after: u64) -> RoomState {
        let mut inner = self.inner.lock().unwrap_or_else(|p| p.into_inner());
        let now = Instant::now();
        Self::reap(&mut inner, now);
        let notice = inner.notices.remove(sid);

        if let Some(state) = self.room_state(&mut inner, sid, after, now) {
            let notice = notice.or_else(|| inner.notices.remove(sid));
            return RoomState { notice, ..state };
        }

        if let Some(waiting) = inner.queue.iter_mut().find(|entry| entry.sid == sid) {
            waiting.country = normalize_country(country);
            waiting.since = now;
        } else {
            inner.queue.push_back(Waiting {
                sid: sid.to_string(),
                country: normalize_country(country),
                since: now,
            });
        }
        self.match_waiting(&mut inner, now);
        let notice = notice.or_else(|| inner.notices.remove(sid));
        self.room_state(&mut inner, sid, after, now)
            .map(|state| RoomState {
                notice: notice.clone(),
                ..state
            })
            .unwrap_or(RoomState {
                status: "searching",
                room_id: None,
                partner: None,
                messages: Vec::new(),
                notice,
                waiting: inner.queue.len(),
            })
    }

    /// Add a message to the current room. Returns the new state so the sender
    /// gets their own message back without waiting for the next poll.
    pub fn send(&self, sid: &str, body: &str, after: u64) -> Option<RoomState> {
        let mut inner = self.inner.lock().unwrap_or_else(|p| p.into_inner());
        let now = Instant::now();
        let room_id = inner.peer_room.get(sid)?.clone();
        let notice = inner.notices.remove(sid);
        inner.next_message_id = inner.next_message_id.wrapping_add(1);
        let message_id = inner.next_message_id;
        let room = inner.rooms.get_mut(&room_id)?;
        let index = room.index_of(sid)?;
        room.last_seen[index] = now;
        room.messages.push(StoredMessage {
            id: message_id,
            from: index,
            body: body.to_string(),
            at: now_ms(),
            system: false,
        });
        if room.messages.len() > MAX_MESSAGES {
            let excess = room.messages.len() - MAX_MESSAGES;
            room.messages.drain(..excess);
        }
        Some(room.render(index, after, notice))
    }

    /// Walk away from the current room (the "New stranger" button). The old
    /// room is discarded and both people are free to be matched again.
    pub fn next(&self, sid: &str, country: &str) -> RoomState {
        let mut inner = self.inner.lock().unwrap_or_else(|p| p.into_inner());
        let now = Instant::now();
        Self::reap(&mut inner, now);
        if let Some((room, other)) = Self::detach(&mut inner, sid) {
            inner
                .notices
                .insert(other.clone(), "stranger_left".to_string());
            let country = room.countries[room.index_of(&other).unwrap_or(0)].clone();
            inner.queue.push_back(Waiting {
                sid: other,
                country,
                since: now,
            });
        }
        inner.queue.retain(|entry| entry.sid != sid);
        inner.queue.push_front(Waiting {
            sid: sid.to_string(),
            country: normalize_country(country),
            since: now,
        });
        self.match_waiting(&mut inner, now);
        let notice = inner.notices.remove(sid);
        self.room_state(&mut inner, sid, 0, now)
            .map(|state| RoomState {
                notice: notice.clone(),
                ..state
            })
            .unwrap_or(RoomState {
                status: "searching",
                room_id: None,
                partner: None,
                messages: Vec::new(),
                notice,
                waiting: inner.queue.len(),
            })
    }

    /// Called from `pagehide` / tab close so the other side does not wait for
    /// the inactivity timeout.
    pub fn leave(&self, sid: &str) {
        let mut inner = self.inner.lock().unwrap_or_else(|p| p.into_inner());
        if let Some((room, other)) = Self::detach(&mut inner, sid) {
            inner
                .notices
                .insert(other.clone(), "stranger_left".to_string());
            let country = room.countries[room.index_of(&other).unwrap_or(0)].clone();
            inner.queue.push_back(Waiting {
                sid: other,
                country,
                since: Instant::now(),
            });
        }
        inner.queue.retain(|entry| entry.sid != sid);
    }

    /// Rate-limit key that never exposes the raw session id.
    pub fn rate_key(&self, sid: &str) -> String {
        format!("room|{}", crate::auth::hash_token(sid))
    }

    // -- internals ----------------------------------------------------------

    /// Returns a live room view, or `None` when the session has no room.
    /// A partner that stopped responding ends the room and re-queues us.
    fn room_state(
        &self,
        inner: &mut Inner,
        sid: &str,
        after: u64,
        now: Instant,
    ) -> Option<RoomState> {
        let room_id = inner.peer_room.get(sid)?.clone();
        let room = inner.rooms.get(&room_id)?;
        let index = room.index_of(sid)?;
        let other = 1 - index;

        if now.duration_since(room.last_seen[other]) > PEER_TIMEOUT {
            let country = room.countries[index].clone();
            Self::detach(inner, sid);
            inner
                .notices
                .insert(sid.to_string(), "stranger_left".to_string());
            inner.queue.push_back(Waiting {
                sid: sid.to_string(),
                country,
                since: now,
            });
            self.match_waiting(inner, now);
            return None;
        }

        let notice = inner.notices.remove(sid);
        let room = inner.rooms.get_mut(&room_id)?;
        room.last_seen[index] = now;
        Some(room.render(index, after, notice))
    }

    /// Removes a room from every index and returns the other participant.
    fn detach(inner: &mut Inner, sid: &str) -> Option<(Room, String)> {
        let room_id = inner.peer_room.remove(sid)?;
        let room = inner.rooms.remove(&room_id)?;
        for peer in &room.peers {
            inner.peer_room.remove(peer);
        }
        let other = room.peers.iter().find(|peer| *peer != sid)?.clone();
        inner.last_partner.insert(sid.to_string(), other.clone());
        inner.last_partner.insert(other.clone(), sid.to_string());
        Some((room, other))
    }

    fn match_waiting(&self, inner: &mut Inner, now: Instant) {
        while inner.queue.len() >= 2 {
            let a = inner.queue.pop_front().unwrap();
            let mut paired = false;
            for index in 0..inner.queue.len() {
                let b = inner.queue.remove(index).unwrap();
                let recent = inner.last_partner.get(&a.sid) == Some(&b.sid)
                    || inner.last_partner.get(&b.sid) == Some(&a.sid);
                if recent {
                    inner.queue.insert(index, b);
                    continue;
                }
                inner.room_seq = inner.room_seq.wrapping_add(1);
                let id = format!("r{}", inner.room_seq);
                let room = Room {
                    id: id.clone(),
                    peers: [a.sid.clone(), b.sid.clone()],
                    countries: [a.country.clone(), b.country.clone()],
                    messages: Vec::new(),
                    last_seen: [now, now],
                };
                inner.peer_room.insert(a.sid.clone(), id.clone());
                inner.peer_room.insert(b.sid.clone(), id.clone());
                inner.notices.insert(a.sid.clone(), "new_match".to_string());
                inner.notices.insert(b.sid, "new_match".to_string());
                inner.rooms.insert(id, room);
                paired = true;
                break;
            }
            if !paired {
                inner.queue.push_front(a);
                break;
            }
        }
    }

    fn reap(inner: &mut Inner, now: Instant) {
        inner
            .queue
            .retain(|entry| now.duration_since(entry.since) < IDLE_TIMEOUT);
        let dead: Vec<String> = inner
            .rooms
            .iter()
            .filter(|(_, room)| {
                room.last_seen
                    .iter()
                    .all(|seen| now.duration_since(*seen) > IDLE_TIMEOUT)
            })
            .map(|(id, _)| id.clone())
            .collect();
        for id in dead {
            if let Some(room) = inner.rooms.remove(&id) {
                for peer in &room.peers {
                    inner.peer_room.remove(peer);
                }
            }
        }
    }
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as i64
}

/// Cloudflare supplies `CF-IPCountry`; the browser may send a coarse hint.
pub fn normalize_country(raw: &str) -> String {
    let code = raw.trim().to_ascii_uppercase();
    if code.len() == 2 && code.bytes().all(|byte| byte.is_ascii_alphabetic()) {
        code
    } else {
        "XX".to_string()
    }
}

pub fn country_from_headers(headers: &HeaderMap) -> Option<String> {
    headers
        .get("cf-ipcountry")
        .and_then(|value| value.to_str().ok())
        .map(normalize_country)
        .filter(|code| code != "XX")
}

pub fn session_cookie(sid: &str, secure: bool) -> String {
    let mut cookie = format!("{COOKIE}={sid}; Path=/; HttpOnly; SameSite=Lax; Max-Age=86400");
    if secure {
        cookie.push_str("; Secure");
    }
    cookie
}

fn header_cookie(headers: &HeaderMap, name: &str) -> Option<String> {
    let raw = headers.get(axum::http::header::COOKIE)?.to_str().ok()?;
    raw.split(';').find_map(|part| {
        let (key, value) = part.trim().split_once('=')?;
        if key != name {
            return None;
        }
        let valid = value.len() >= 20
            && value.len() <= 90
            && value
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_');
        valid.then(|| value.to_string())
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::HeaderMap;

    fn sid(n: u8) -> String {
        format!("session-token-number-{n:02}-abcdefghijklmnop")
    }

    #[test]
    fn matches_two_visitors_and_relays_only_to_the_pair() {
        let rooms = Rooms::new();
        let a = sid(1);
        let b = sid(2);
        let c = sid(3);

        assert_eq!(rooms.enter(&a, "ID", 0).status, "searching");
        let matched = rooms.enter(&b, "US", 0);
        assert_eq!(matched.status, "matched");
        assert_eq!(matched.partner.unwrap().country, "ID");
        assert_eq!(matched.notice.as_deref(), Some("new_match"));

        let a_view = rooms.enter(&a, "ID", 0);
        assert_eq!(a_view.status, "matched");
        assert_eq!(a_view.partner.unwrap().country, "US");
        assert_eq!(rooms.enter(&c, "DE", 0).status, "searching");

        rooms.send(&a, "hello", 0);
        let b_view = rooms.enter(&b, "US", 0);
        assert_eq!(b_view.messages.len(), 1);
        assert_eq!(b_view.messages[0].body, "hello");
        assert!(!b_view.messages[0].mine);
        assert_eq!(b_view.messages[0].country, "ID");
        assert_eq!(rooms.enter(&c, "DE", 0).messages.len(), 0);
    }

    #[test]
    fn next_pairs_with_a_new_stranger() {
        let rooms = Rooms::new();
        let a = sid(1);
        let b = sid(2);
        let c = sid(3);
        rooms.enter(&a, "ID", 0);
        rooms.enter(&b, "US", 0);
        rooms.enter(&c, "FR", 0);
        let state = rooms.next(&a, "ID");
        assert_eq!(state.status, "matched");
        assert_eq!(state.partner.unwrap().country, "FR");
        let b_view = rooms.enter(&b, "US", 0);
        assert_eq!(b_view.status, "searching");
        assert_eq!(b_view.notice.as_deref(), Some("stranger_left"));
    }

    #[test]
    fn leaving_frees_the_partner() {
        let rooms = Rooms::new();
        let a = sid(1);
        let b = sid(2);
        rooms.enter(&a, "ID", 0);
        rooms.enter(&b, "US", 0);
        rooms.leave(&a);
        let state = rooms.enter(&b, "US", 0);
        assert_eq!(state.status, "searching");
        assert_eq!(state.notice.as_deref(), Some("stranger_left"));
    }

    #[test]
    fn session_cookie_is_only_minted_when_missing() {
        let rooms = Rooms::new();
        let (first, cookie) = rooms.session(&HeaderMap::new());
        assert!(cookie.is_some());
        let mut headers = HeaderMap::new();
        headers.insert(
            axum::http::header::COOKIE,
            format!("tt_sid={first}").parse().unwrap(),
        );
        let (second, cookie) = rooms.session(&headers);
        assert_eq!(first, second);
        assert!(cookie.is_none());
    }

    #[test]
    fn normalizes_country_codes() {
        assert_eq!(normalize_country(" id "), "ID");
        assert_eq!(normalize_country("T1"), "XX");
    }
}
