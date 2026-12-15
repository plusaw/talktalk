use std::{
    fs,
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};

use serde::Serialize;

use r2d2::Pool;
use r2d2_sqlite::SqliteConnectionManager;
use rusqlite::{params, Connection, OptionalExtension, Row};

use crate::{
    auth::{hash_password, new_id, new_token},
    error::ApiError,
    models::{AnswerItem, InboxItem, PrivateUser, ProfileSummary, PublicProfile},
};

const SCHEMA: &str = r#"
CREATE TABLE IF NOT EXISTS users (
    id            TEXT PRIMARY KEY,
    handle        TEXT NOT NULL UNIQUE COLLATE NOCASE,
    display_name  TEXT NOT NULL,
    bio           TEXT NOT NULL DEFAULT '',
    prompt        TEXT NOT NULL DEFAULT 'Ask me anything. I can take it.',
    avatar        TEXT NOT NULL DEFAULT '🔥',
    accent        TEXT NOT NULL DEFAULT 'ember',
    password_hash TEXT NOT NULL,
    accepting     INTEGER NOT NULL DEFAULT 1,
    created_at    INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS sessions (
    token_hash TEXT PRIMARY KEY,
    user_id    TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    created_at INTEGER NOT NULL,
    expires_at INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS questions (
    id          TEXT PRIMARY KEY,
    user_id     TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    body        TEXT NOT NULL,
    answer      TEXT,
    status      TEXT NOT NULL CHECK (status IN ('pending', 'answered')),
    created_at  INTEGER NOT NULL,
    answered_at INTEGER
);

CREATE INDEX IF NOT EXISTS idx_questions_user_status_created
    ON questions(user_id, status, created_at DESC);

CREATE INDEX IF NOT EXISTS idx_questions_status_answered
    ON questions(status, answered_at DESC);

CREATE INDEX IF NOT EXISTS idx_sessions_expires
    ON sessions(expires_at);

CREATE TABLE IF NOT EXISTS messages (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    body        TEXT NOT NULL,
    country     TEXT NOT NULL DEFAULT 'XX',
    sid_hash    TEXT NOT NULL DEFAULT '',
    system      INTEGER NOT NULL DEFAULT 0,
    created_at  INTEGER NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_messages_id ON messages(id DESC);
"#;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChatMessage {
    pub id: i64,
    pub body: String,
    pub country: String,
    pub created_at: i64,
    pub mine: bool,
    pub system: bool,
}

#[derive(Clone)]
pub struct Db {
    pool: Pool<SqliteConnectionManager>,
}

impl Db {
    pub fn open(path: &Path) -> Result<Self, ApiError> {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent).map_err(|err| {
                    tracing::error!(error = %err, "could not create database directory");
                    ApiError::internal()
                })?;
            }
        }

        let manager = SqliteConnectionManager::file(path).with_init(|conn| {
            conn.execute_batch(
                "PRAGMA foreign_keys = ON; PRAGMA busy_timeout = 5000; PRAGMA synchronous = NORMAL;",
            )?;
            Ok(())
        });

        let pool = Pool::builder().max_size(8).build(manager)?;
        let db = Self { pool };

        {
            let conn = db.pool.get()?;
            // WAL lets readers continue while a single writer commits.
            let _mode: String =
                conn.query_row("PRAGMA journal_mode = WAL", [], |row| row.get(0))?;
            conn.execute_batch(SCHEMA)?;
            conn.pragma_update(None, "user_version", 2)?;
        }

        Ok(db)
    }

    /// Runs a blocking SQLite closure on Tokio's blocking pool.
    pub async fn run<F, T>(&self, f: F) -> Result<T, ApiError>
    where
        F: FnOnce(&mut Connection) -> Result<T, ApiError> + Send + 'static,
        T: Send + 'static,
    {
        let pool = self.pool.clone();
        tokio::task::spawn_blocking(move || {
            let mut conn = pool.get()?;
            f(&mut conn)
        })
        .await?
    }

    pub async fn insert_message(
        &self,
        body: &str,
        country: &str,
        sid_hash: &str,
        system: bool,
    ) -> Result<ChatMessage, ApiError> {
        let body = body.to_string();
        let country = country.to_string();
        let sid_hash = sid_hash.to_string();
        self.run(move |conn| {
            let created_at = now_ms();
            conn.execute(
                "INSERT INTO messages (body, country, sid_hash, system, created_at) VALUES (?1, ?2, ?3, ?4, ?5)",
                params![body, country, sid_hash, if system { 1 } else { 0 }, created_at],
            )?;
            let id = conn.last_insert_rowid();
            Ok(ChatMessage {
                id,
                body,
                country,
                created_at,
                mine: true,
                system,
            })
        })
        .await
    }

    pub async fn list_messages(
        &self,
        before: Option<i64>,
        limit: u32,
        sid_hash: Option<String>,
    ) -> Result<(Vec<ChatMessage>, bool), ApiError> {
        let fetch = (limit.clamp(1, 100) as i64) + 1;
        self.run(move |conn| {
            let mut values: Vec<&dyn rusqlite::ToSql> = Vec::new();
            let sql = if let Some(id) = before.as_ref() {
                values.push(id);
                values.push(&fetch);
                "SELECT id, body, country, sid_hash, system, created_at FROM messages WHERE id < ?1 ORDER BY id DESC LIMIT ?2"
            } else {
                values.push(&fetch);
                "SELECT id, body, country, sid_hash, system, created_at FROM messages ORDER BY id DESC LIMIT ?1"
            };
            let mut stmt = conn.prepare(sql)?;
            let mut messages: Vec<ChatMessage> = stmt
                .query_map(rusqlite::params_from_iter(values), |row| {
                    row_to_message(row, sid_hash.as_deref())
                })?
                .collect::<Result<Vec<_>, _>>()?;
            let has_more = messages.len() as i64 > fetch - 1;
            if has_more {
                messages.truncate((fetch - 1) as usize);
            }
            messages.reverse();
            Ok((messages, has_more))
        })
        .await
    }

    pub fn seed_welcome(&self) -> Result<bool, ApiError> {
        {
            let conn = self.pool.get()?;
            let count: i64 =
                conn.query_row("SELECT COUNT(*) FROM messages", [], |row| row.get(0))?;
            if count > 0 {
                return Ok(false);
            }
            let now = now_ms();
            for (offset, body) in [
                "Welcome to talktalk. No account, no name — just talk.",
                "Say hi. Someone somewhere is online right now.",
                "Be kind. The person on the other side is real too.",
            ]
            .iter()
            .enumerate()
            {
                conn.execute(
                    "INSERT INTO messages (body, country, sid_hash, system, created_at) VALUES (?1, 'XX', '', 1, ?2)",
                    params![body, now + offset as i64],
                )?;
            }
            Ok(true)
        }
    }

    /// Flushes the WAL into the main database file during graceful shutdown.
    pub async fn checkpoint(&self) {
        let pool = self.pool.clone();
        let _ = tokio::task::spawn_blocking(move || -> Result<(), ApiError> {
            let conn = pool.get()?;
            conn.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(()))?;
            Ok(())
        })
        .await;
    }

    /// Inserts the example page the first time an empty database boots.
    pub fn seed_demo_if_empty(&self) -> Result<bool, ApiError> {
        let mut conn = self.pool.get()?;
        let count: i64 = conn.query_row("SELECT COUNT(*) FROM users", [], |row| row.get(0))?;
        if count > 0 {
            return Ok(false);
        }

        let now = now_ms();
        let demo_id = new_id();
        // Nobody knows this password: it is random and thrown away.
        let password_hash = hash_password(&new_token())?;

        let tx = conn.transaction()?;
        tx.execute(
            "INSERT INTO users (id, handle, display_name, bio, prompt, avatar, accent, password_hash, accepting, created_at)
             VALUES (?1, 'demo', ?2, ?3, ?4, ?5, 'ember', ?6, 1, ?7)",
            params![
                demo_id,
                "Mira",
                "Professional overthinker. I answer everything — eventually.",
                "Ask me the thing you'd never ask out loud.",
                "🔥",
                password_hash,
                now - 30 * 86_400_000i64,
            ],
        )?;

        let seeds: [(&str, &str, i64); 4] = [
            (
                "what's the most unhinged thing you've done for a crush?",
                "Learned his entire football team's starting lineup. We lasted three weeks. I still know the lineup.",
                2 * 3_600_000i64,
            ),
            (
                "be honest — how many tabs are open on your phone right now?",
                "94. My browser has started showing me the little ':D' face. I'm seeking help.",
                26 * 3_600_000i64,
            ),
            (
                "what's a hill you will die on?",
                "Voice notes over 45 seconds are podcasts. Send a calendar invite next time.",
                3 * 86_400_000i64,
            ),
            (
                "worst date ever?",
                "He brought his mom. She was lovely. He asked me to split her meal.",
                6 * 86_400_000i64,
            ),
        ];

        for (body, answer, age) in seeds {
            tx.execute(
                "INSERT INTO questions (id, user_id, body, answer, status, created_at, answered_at)
                 VALUES (?1, ?2, ?3, ?4, 'answered', ?5, ?6)",
                params![
                    new_id(),
                    demo_id,
                    body,
                    answer,
                    now - age - 3_600_000,
                    now - age
                ],
            )?;
        }
        tx.commit()?;
        Ok(true)
    }
}

pub fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

pub fn row_to_private_user(row: &Row<'_>) -> rusqlite::Result<PrivateUser> {
    Ok(PrivateUser {
        id: row.get(0)?,
        handle: row.get(1)?,
        display_name: row.get(2)?,
        bio: row.get(3)?,
        prompt: row.get(4)?,
        avatar: row.get(5)?,
        accent: row.get(6)?,
        accepting: row.get::<_, i64>(7)? != 0,
        created_at: row.get(8)?,
    })
}

pub fn row_to_public_profile(row: &Row<'_>) -> rusqlite::Result<PublicProfile> {
    Ok(PublicProfile {
        handle: row.get(0)?,
        display_name: row.get(1)?,
        bio: row.get(2)?,
        prompt: row.get(3)?,
        avatar: row.get(4)?,
        accent: row.get(5)?,
        accepting: row.get::<_, i64>(6)? != 0,
        published: row.get(7)?,
    })
}

pub fn row_to_answer(row: &Row<'_>) -> rusqlite::Result<AnswerItem> {
    Ok(AnswerItem {
        id: row.get(0)?,
        body: row.get(1)?,
        answer: row.get::<_, Option<String>>(2)?.unwrap_or_default(),
        answered_at: row.get::<_, Option<i64>>(3)?.unwrap_or(0),
        profile: ProfileSummary {
            handle: row.get(4)?,
            display_name: row.get(5)?,
            avatar: row.get(6)?,
            accent: row.get(7)?,
        },
    })
}

pub fn row_to_inbox_item(row: &Row<'_>) -> rusqlite::Result<InboxItem> {
    Ok(InboxItem {
        id: row.get(0)?,
        body: row.get(1)?,
        answer: row.get(2)?,
        status: row.get(3)?,
        created_at: row.get(4)?,
        answered_at: row.get(5)?,
    })
}

pub const USER_COLUMNS: &str =
    "id, handle, display_name, bio, prompt, avatar, accent, accepting, created_at";

pub fn load_private_user(
    conn: &Connection,
    user_id: &str,
) -> Result<Option<PrivateUser>, ApiError> {
    let sql = format!("SELECT {USER_COLUMNS} FROM users WHERE id = ?1");
    let user = conn
        .query_row(&sql, params![user_id], row_to_private_user)
        .optional()?;
    Ok(user)
}

pub fn counts(conn: &Connection, user_id: &str) -> Result<(i64, i64), ApiError> {
    let pending: i64 = conn.query_row(
        "SELECT COUNT(*) FROM questions WHERE user_id = ?1 AND status = 'pending'",
        params![user_id],
        |row| row.get(0),
    )?;
    let published: i64 = conn.query_row(
        "SELECT COUNT(*) FROM questions WHERE user_id = ?1 AND status = 'answered'",
        params![user_id],
        |row| row.get(0),
    )?;
    Ok((pending, published))
}

pub fn cleanup_sessions(conn: &Connection, now: i64) -> Result<(), ApiError> {
    conn.execute("DELETE FROM sessions WHERE expires_at <= ?1", params![now])?;
    Ok(())
}

pub fn find_profile(
    conn: &Connection,
    handle: &str,
) -> Result<Option<(String, PublicProfile)>, ApiError> {
    let row = conn
        .query_row(
            "SELECT u.handle, u.display_name, u.bio, u.prompt, u.avatar, u.accent, u.accepting,
                    (SELECT COUNT(*) FROM questions q WHERE q.user_id = u.id AND q.status = 'answered'),
                    u.id
             FROM users u WHERE u.handle = ?1",
            params![handle],
            |row| Ok((row_to_public_profile(row)?, row.get::<_, String>(8)?)),
        )
        .optional()?;
    Ok(row.map(|(profile, id)| (id, profile)))
}

pub fn fetch_answers_for_user(
    conn: &Connection,
    user_id: &str,
    before: Option<i64>,
    limit: i64,
) -> Result<(Vec<AnswerItem>, Option<i64>), ApiError> {
    let mut stmt = conn.prepare(
        "SELECT q.id, q.body, q.answer, q.answered_at, u.handle, u.display_name, u.avatar, u.accent
         FROM questions q JOIN users u ON u.id = q.user_id
         WHERE q.user_id = ?1 AND q.status = 'answered' AND (?2 IS NULL OR q.answered_at < ?2)
         ORDER BY q.answered_at DESC, q.rowid DESC
         LIMIT ?3",
    )?;
    let rows = stmt.query_map(params![user_id, before, limit + 1], row_to_answer)?;
    let mut items = rows.collect::<Result<Vec<_>, _>>()?;
    let next_cursor = if items.len() as i64 > limit {
        items.truncate(limit as usize);
        items.last().map(|item| item.answered_at)
    } else {
        None
    };
    Ok((items, next_cursor))
}

pub fn fetch_wall(
    conn: &Connection,
    before: Option<i64>,
    limit: i64,
) -> Result<(Vec<AnswerItem>, Option<i64>), ApiError> {
    let mut stmt = conn.prepare(
        "SELECT q.id, q.body, q.answer, q.answered_at, u.handle, u.display_name, u.avatar, u.accent
         FROM questions q JOIN users u ON u.id = q.user_id
         WHERE q.status = 'answered' AND (?1 IS NULL OR q.answered_at < ?1)
         ORDER BY q.answered_at DESC, q.rowid DESC
         LIMIT ?2",
    )?;
    let rows = stmt.query_map(params![before, limit + 1], row_to_answer)?;
    let mut items = rows.collect::<Result<Vec<_>, _>>()?;
    let next_cursor = if items.len() as i64 > limit {
        items.truncate(limit as usize);
        items.last().map(|item| item.answered_at)
    } else {
        None
    };
    Ok((items, next_cursor))
}

fn row_to_message(
    row: &rusqlite::Row<'_>,
    sid_hash: Option<&str>,
) -> Result<ChatMessage, rusqlite::Error> {
    let stored_hash: String = row.get(3)?;
    let system: i64 = row.get(4)?;
    Ok(ChatMessage {
        id: row.get(0)?,
        body: row.get(1)?,
        country: row.get(2)?,
        created_at: row.get(5)?,
        mine: sid_hash.is_some() && sid_hash == Some(stored_hash.as_str()),
        system: system != 0,
    })
}
