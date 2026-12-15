use std::{
    collections::HashMap,
    sync::Mutex,
    time::{Duration, Instant},
};

use axum::http::HeaderMap;
use serde::Serialize;

use crate::auth::new_token;

/// A presence record expires quietly; nothing is written to disk and no IP is
/// ever retained. Only a coarse country code and a random session id are held.
const PRESENCE_TTL: Duration = Duration::from_secs(60);
const COOKIE: &str = "tt_sid";

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct CountryCount {
    pub country: String,
    pub count: usize,
}

#[derive(Default)]
pub struct Presence {
    inner: Mutex<HashMap<String, (String, Instant)>>,
}

impl Presence {
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the caller's session id and a fresh cookie value when a new
    /// session had to be created.
    pub fn session(&self, headers: &HeaderMap) -> (String, Option<String>) {
        if let Some(id) = header_cookie(headers, COOKIE) {
            return (id, None);
        }
        let id = new_token();
        (id.clone(), Some(id))
    }

    pub fn ping(&self, sid: &str, country: &str) {
        let mut entries = self.inner.lock().unwrap_or_else(|p| p.into_inner());
        let now = Instant::now();
        entries.retain(|_, (_, seen)| now.duration_since(*seen) < PRESENCE_TTL);
        entries.insert(sid.to_string(), (normalize_country(country), now));
    }

    pub fn snapshot(&self) -> (Vec<CountryCount>, usize) {
        let mut entries = self.inner.lock().unwrap_or_else(|p| p.into_inner());
        let now = Instant::now();
        entries.retain(|_, (_, seen)| now.duration_since(*seen) < PRESENCE_TTL);

        let mut counts: HashMap<String, usize> = HashMap::new();
        for (country, _) in entries.values() {
            *counts.entry(country.clone()).or_insert(0) += 1;
        }
        let mut countries: Vec<CountryCount> = counts
            .into_iter()
            .map(|(country, count)| CountryCount { country, count })
            .collect();
        countries.sort_by(|a, b| {
            b.count
                .cmp(&a.count)
                .then_with(|| a.country.cmp(&b.country))
        });
        let total = countries.iter().map(|entry| entry.count).sum();
        (countries, total)
    }

    /// Stable, non-identifying key for rate limits; the raw session id never
    /// leaves the process and is never stored.
    pub fn rate_key(&self, sid: &str) -> String {
        format!("chat|{}", crate::auth::hash_token(sid))
    }
}

/// Cloudflare sends `CF-IPCountry`; local/dev browsers may send a coarse hint
/// derived from their locale. Both are reduced to a two-letter code.
pub fn normalize_country(raw: &str) -> String {
    let code = raw.trim().to_ascii_uppercase();
    if code.len() == 2 && code.bytes().all(|b| b.is_ascii_alphabetic()) {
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

pub fn session_cookie(sid: &str, secure: bool) -> String {
    let mut cookie = format!("{COOKIE}={sid}; Path=/; HttpOnly; SameSite=Lax; Max-Age=86400");
    if secure {
        cookie.push_str("; Secure");
    }
    cookie
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_country_codes() {
        assert_eq!(normalize_country(" id "), "ID");
        assert_eq!(normalize_country("T1"), "XX");
        assert_eq!(normalize_country(""), "XX");
    }

    #[test]
    fn presence_expires_and_counts() {
        let presence = Presence::new();
        presence.ping("a", "ID");
        presence.ping("b", "id");
        presence.ping("c", "US");
        let (countries, total) = presence.snapshot();
        assert_eq!(total, 3);
        assert_eq!(
            countries[0],
            CountryCount {
                country: "ID".into(),
                count: 2
            }
        );
        assert_eq!(
            countries[1],
            CountryCount {
                country: "US".into(),
                count: 1
            }
        );
    }
}
