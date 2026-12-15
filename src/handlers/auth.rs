use std::time::Duration;

use axum::{
    extract::State,
    http::{header, HeaderMap, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
};
use rusqlite::{params, OptionalExtension};
use serde::Deserialize;

use crate::{
    auth::{
        self, clear_session_cookie, hash_password_async, new_id, new_token, request_is_https,
        session_cookie, session_token_from_headers, verify_password_async, AuthUser,
    },
    db::{cleanup_sessions, counts, load_private_user, now_ms},
    error::{json_payload, ApiError, ApiJson},
    handlers::{json_response, json_with_cookie},
    models::{
        validate_display_name, validate_handle, validate_password, MeResponse, DEFAULT_PROMPT,
    },
    rate_limit::{human_retry, ClientIp},
    AppState,
};

#[derive(Debug, Deserialize)]
pub struct RegisterReq {
    #[serde(default)]
    pub handle: String,
    #[serde(default)]
    pub display_name: String,
    #[serde(default)]
    pub password: String,
}

#[derive(Debug, Deserialize)]
pub struct LoginReq {
    #[serde(default)]
    pub handle: String,
    #[serde(default)]
    pub password: String,
}

fn invalid_credentials() -> ApiError {
    ApiError::new(
        StatusCode::UNAUTHORIZED,
        "invalid_credentials",
        "Wrong handle or password.",
    )
}

pub async fn register(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    headers: HeaderMap,
    payload: ApiJson<RegisterReq>,
) -> Result<Response, ApiError> {
    let req = json_payload(payload)?;

    let handle = validate_handle(&req.handle).map_err(|msg| ApiError::validation("handle", msg))?;
    let display_name = validate_display_name(&req.display_name)
        .map_err(|msg| ApiError::validation("display_name", msg))?;
    validate_password(&req.password).map_err(|msg| ApiError::validation("password", msg))?;

    let key = state.limiter.hash_key(&["register", &ip]);
    if let Err(retry) = state.limiter.check(key, 10, Duration::from_secs(3600)) {
        return Err(ApiError::too_many(
            retry,
            format!(
                "Too many new pages from this connection. Try again in {}.",
                human_retry(retry)
            ),
        ));
    }

    let password_hash = hash_password_async(req.password).await?;
    let secure = request_is_https(&headers, &state);
    let token = new_token();
    let cookie = session_cookie(&token, secure);
    let token_hash = auth::hash_token(&token);
    let user_id = new_id();
    let now = now_ms();
    let handle_for_db = handle;

    let me = state
        .db
        .run(move |conn| {
            let tx = conn.transaction()?;
            let insert = tx.execute(
                "INSERT INTO users (id, handle, display_name, bio, prompt, avatar, accent, password_hash, accepting, created_at)
                 VALUES (?1, ?2, ?3, '', ?4, '🔥', 'ember', ?5, 1, ?6)",
                params![
                    &user_id,
                    &handle_for_db,
                    &display_name,
                    DEFAULT_PROMPT,
                    &password_hash,
                    now
                ],
            );
            if let Err(err) = insert {
                return match err {
                    rusqlite::Error::SqliteFailure(code, _)
                        if code.code == rusqlite::ErrorCode::ConstraintViolation =>
                    {
                        Err(ApiError::conflict(
                            "That handle is already taken. Try another one.",
                        ))
                    }
                    other => Err(other.into()),
                };
            }
            tx.execute(
                "INSERT INTO sessions (token_hash, user_id, created_at, expires_at) VALUES (?1, ?2, ?3, ?4)",
                params![&token_hash, &user_id, now, now + auth::SESSION_TTL_MS],
            )?;
            cleanup_sessions(&tx, now)?;
            tx.commit()?;
            let user = load_private_user(conn, &user_id)?.ok_or_else(ApiError::internal)?;
            Ok(MeResponse {
                user,
                pending: 0,
                published: 0,
            })
        })
        .await?;

    Ok(json_with_cookie(StatusCode::CREATED, &me, &cookie))
}

pub async fn login(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    headers: HeaderMap,
    payload: ApiJson<LoginReq>,
) -> Result<Response, ApiError> {
    let req = json_payload(payload)?;
    let handle = req.handle.trim().to_ascii_lowercase();

    let key_ip = state.limiter.hash_key(&["login:ip", &ip]);
    if let Err(retry) = state.limiter.check(key_ip, 20, Duration::from_secs(900)) {
        return Err(ApiError::too_many(
            retry,
            format!(
                "Too many sign-in attempts. Try again in {}.",
                human_retry(retry)
            ),
        ));
    }
    if !handle.is_empty() {
        let key_pair = state.limiter.hash_key(&["login:pair", &ip, &handle]);
        if let Err(retry) = state.limiter.check(key_pair, 8, Duration::from_secs(900)) {
            return Err(ApiError::too_many(
                retry,
                format!(
                    "Too many sign-in attempts. Try again in {}.",
                    human_retry(retry)
                ),
            ));
        }
    }

    if handle.is_empty() || req.password.is_empty() {
        return Err(invalid_credentials());
    }

    let handle_for_db = handle.clone();
    let found: Option<(String, String)> = state
        .db
        .run(move |conn| {
            let row = conn
                .query_row(
                    "SELECT id, password_hash FROM users WHERE handle = ?1",
                    params![handle_for_db],
                    |row| Ok((row.get(0)?, row.get(1)?)),
                )
                .optional()?;
            Ok(row)
        })
        .await?;

    let (user_id, password_hash) = match found {
        Some((id, hash)) => (id, Some(hash)),
        None => (String::new(), None),
    };
    let valid = verify_password_async(req.password, password_hash).await;
    if !valid || user_id.is_empty() {
        return Err(invalid_credentials());
    }

    let secure = request_is_https(&headers, &state);
    let token = new_token();
    let cookie = session_cookie(&token, secure);
    let token_hash = auth::hash_token(&token);
    let now = now_ms();

    let me = state
        .db
        .run(move |conn| {
            conn.execute(
                "INSERT INTO sessions (token_hash, user_id, created_at, expires_at) VALUES (?1, ?2, ?3, ?4)",
                params![&token_hash, &user_id, now, now + auth::SESSION_TTL_MS],
            )?;
            cleanup_sessions(conn, now)?;
            let (pending, published) = counts(conn, &user_id)?;
            let user = load_private_user(conn, &user_id)?.ok_or_else(ApiError::unauthorized)?;
            Ok(MeResponse {
                user,
                pending,
                published,
            })
        })
        .await?;

    Ok(json_with_cookie(StatusCode::OK, &me, &cookie))
}

pub async fn logout(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    let secure = request_is_https(&headers, &state);
    if let Some(token) = session_token_from_headers(&headers) {
        let token_hash = auth::hash_token(&token);
        let _ = state
            .db
            .run(move |conn| {
                conn.execute(
                    "DELETE FROM sessions WHERE token_hash = ?1",
                    params![token_hash],
                )?;
                Ok(())
            })
            .await;
    }

    let mut response = StatusCode::NO_CONTENT.into_response();
    if let Ok(value) = HeaderValue::from_str(&clear_session_cookie(secure)) {
        response.headers_mut().insert(header::SET_COOKIE, value);
    }
    Ok(response)
}

pub async fn me(State(state): State<AppState>, user: AuthUser) -> Result<Response, ApiError> {
    let me = state
        .db
        .run(move |conn| {
            let (pending, published) = counts(conn, &user.id)?;
            let user = load_private_user(conn, &user.id)?.ok_or_else(ApiError::unauthorized)?;
            Ok(MeResponse {
                user,
                pending,
                published,
            })
        })
        .await?;
    Ok(json_response(StatusCode::OK, &me))
}
