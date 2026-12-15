use std::sync::OnceLock;

use argon2::{
    password_hash::{rand_core::OsRng, PasswordHash, PasswordHasher, PasswordVerifier, SaltString},
    Argon2,
};
use axum::{
    extract::FromRequestParts,
    http::{header, request::Parts, HeaderMap},
};
use base64::Engine;
use rand::RngCore;
use sha2::{Digest, Sha256};

use crate::{db::now_ms, error::ApiError, AppState};

pub const SESSION_COOKIE: &str = "tt_session";
pub const SESSION_TTL_MS: i64 = 30 * 24 * 60 * 60 * 1000;
const SESSION_MAX_AGE_SECS: i64 = 30 * 24 * 60 * 60;

pub fn new_token() -> String {
    let mut bytes = [0u8; 32];
    OsRng.fill_bytes(&mut bytes);
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(bytes)
}

pub fn new_id() -> String {
    let mut bytes = [0u8; 16];
    OsRng.fill_bytes(&mut bytes);
    hex::encode(bytes)
}

pub fn hash_token(token: &str) -> String {
    hex::encode(Sha256::digest(token.as_bytes()))
}

pub fn hash_password(password: &str) -> Result<String, ApiError> {
    let salt = SaltString::generate(&mut OsRng);
    Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map(|hash| hash.to_string())
        .map_err(|err| {
            tracing::error!(error = %err, "password hashing failed");
            ApiError::internal()
        })
}

pub fn verify_password(password: &str, encoded_hash: &str) -> bool {
    match PasswordHash::new(encoded_hash) {
        Ok(parsed) => Argon2::default()
            .verify_password(password.as_bytes(), &parsed)
            .is_ok(),
        Err(_) => false,
    }
}

/// Runs a real Argon2 verification even when the handle does not exist, so
/// response timing does not reveal which handles are registered.
pub fn dummy_verify(password: &str) -> bool {
    static DUMMY_HASH: OnceLock<String> = OnceLock::new();
    let hash = DUMMY_HASH
        .get_or_init(|| hash_password("talktalk-dummy-password-for-timing").unwrap_or_default());
    let _ = verify_password(password, hash);
    false
}

pub async fn hash_password_async(password: String) -> Result<String, ApiError> {
    tokio::task::spawn_blocking(move || hash_password(&password)).await?
}

pub async fn verify_password_async(password: String, encoded_hash: Option<String>) -> bool {
    tokio::task::spawn_blocking(move || match encoded_hash {
        Some(hash) => verify_password(&password, &hash),
        None => dummy_verify(&password),
    })
    .await
    .unwrap_or(false)
}

pub fn session_token_from_headers(headers: &HeaderMap) -> Option<String> {
    for value in headers.get_all(header::COOKIE) {
        let Ok(raw) = value.to_str() else { continue };
        for pair in raw.split(';') {
            if let Some((name, value)) = pair.trim().split_once('=') {
                if name == SESSION_COOKIE && !value.is_empty() {
                    return Some(value.to_string());
                }
            }
        }
    }
    None
}

fn forwarded_proto(headers: &HeaderMap) -> Option<String> {
    headers
        .get("x-forwarded-proto")
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.split(',').next())
        .map(|value| value.trim().to_ascii_lowercase())
        .filter(|value| !value.is_empty())
}

/// Decides whether the session cookie should carry `Secure`.
pub fn request_is_https(headers: &HeaderMap, state: &AppState) -> bool {
    match state.config.cookie_secure {
        crate::config::CookieSecure::Always => true,
        crate::config::CookieSecure::Never => false,
        crate::config::CookieSecure::Auto => forwarded_proto(headers)
            .map(|proto| proto == "https")
            .unwrap_or_else(|| state.config.public_url.starts_with("https://")),
    }
}

pub fn session_cookie(token: &str, secure: bool) -> String {
    let mut cookie = format!(
        "{SESSION_COOKIE}={token}; Path=/; HttpOnly; SameSite=Lax; Max-Age={SESSION_MAX_AGE_SECS}"
    );
    if secure {
        cookie.push_str("; Secure");
    }
    cookie
}

pub fn clear_session_cookie(secure: bool) -> String {
    let mut cookie = format!("{SESSION_COOKIE}=; Path=/; HttpOnly; SameSite=Lax; Max-Age=0");
    if secure {
        cookie.push_str("; Secure");
    }
    cookie
}

pub fn insert_session(
    conn: &rusqlite::Connection,
    user_id: &str,
    token: &str,
    now: i64,
) -> Result<(), ApiError> {
    conn.execute(
        "INSERT INTO sessions (token_hash, user_id, created_at, expires_at) VALUES (?1, ?2, ?3, ?4)",
        rusqlite::params![hash_token(token), user_id, now, now + SESSION_TTL_MS],
    )?;
    Ok(())
}

/// Extractor that resolves the signed-in owner or rejects with 401.
#[derive(Clone, Debug)]
pub struct AuthUser {
    pub id: String,
    pub handle: String,
}

impl FromRequestParts<AppState> for AuthUser {
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let token =
            session_token_from_headers(&parts.headers).ok_or_else(ApiError::unauthorized)?;
        let token_hash = hash_token(&token);
        let now = now_ms();
        state
            .db
            .run(move |conn| {
                let row = conn
                    .query_row(
                        "SELECT u.id, u.handle
                         FROM sessions s JOIN users u ON u.id = s.user_id
                         WHERE s.token_hash = ?1 AND s.expires_at > ?2",
                        rusqlite::params![token_hash, now],
                        |row| {
                            Ok(AuthUser {
                                id: row.get(0)?,
                                handle: row.get(1)?,
                            })
                        },
                    )
                    .ok();
                row.ok_or_else(ApiError::unauthorized)
            })
            .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn password_roundtrip() {
        let hash = hash_password("correct horse battery").unwrap();
        assert!(hash.starts_with("$argon2id$"));
        assert!(verify_password("correct horse battery", &hash));
        assert!(!verify_password("wrong password", &hash));
        assert!(!dummy_verify("anything"));
    }

    #[test]
    fn tokens_are_unique_and_hashable() {
        let a = new_token();
        let b = new_token();
        assert_ne!(a, b);
        assert!(a.len() >= 40);
        assert_eq!(hash_token(&a).len(), 64);
    }

    #[test]
    fn cookie_header_parsing() {
        let mut headers = HeaderMap::new();
        headers.insert(
            header::COOKIE,
            "theme=dark; tt_session=abc123; other=1".parse().unwrap(),
        );
        assert_eq!(
            session_token_from_headers(&headers).as_deref(),
            Some("abc123")
        );
        headers.insert(header::COOKIE, "theme=dark".parse().unwrap());
        assert!(session_token_from_headers(&headers).is_none());
    }
}
