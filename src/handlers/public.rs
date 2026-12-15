use std::time::Duration;

use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    response::Response,
    Json,
};
use rusqlite::params;
use serde::Deserialize;
use serde_json::json;

use crate::{
    auth::new_id,
    db::{fetch_answers_for_user, fetch_wall, find_profile, now_ms},
    error::{json_payload, ApiError, ApiJson},
    handlers::{json_response, parse_before, parse_limit},
    models::{validate_question, ProfileResponse, WallResponse},
    rate_limit::{human_retry, ClientIp},
    AppState,
};

#[derive(Debug, Default, Deserialize)]
pub struct PageQuery {
    pub before: Option<String>,
    pub limit: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct AskReq {
    #[serde(default)]
    pub body: String,
    #[serde(default)]
    pub website: String,
}

pub async fn get_profile(
    State(state): State<AppState>,
    Path(handle): Path<String>,
    Query(query): Query<PageQuery>,
) -> Result<Json<ProfileResponse>, ApiError> {
    let handle = handle.trim().to_ascii_lowercase();
    let before = parse_before(query.before.as_deref())?;
    let limit = parse_limit(query.limit.as_deref(), 20, 50);

    let response = state
        .db
        .run(move |conn| {
            let Some((user_id, profile)) = find_profile(conn, &handle)? else {
                return Err(ApiError::not_found("That page doesn't exist (yet)."));
            };
            let (answers, next_cursor) = fetch_answers_for_user(conn, &user_id, before, limit)?;
            Ok(ProfileResponse {
                profile,
                answers,
                next_cursor,
            })
        })
        .await?;

    Ok(Json(response))
}

pub async fn get_profile_answers(
    State(state): State<AppState>,
    Path(handle): Path<String>,
    Query(query): Query<PageQuery>,
) -> Result<Json<WallResponse>, ApiError> {
    let handle = handle.trim().to_ascii_lowercase();
    let before = parse_before(query.before.as_deref())?;
    let limit = parse_limit(query.limit.as_deref(), 20, 50);

    let response = state
        .db
        .run(move |conn| {
            let Some((user_id, _profile)) = find_profile(conn, &handle)? else {
                return Err(ApiError::not_found("That page doesn't exist (yet)."));
            };
            let (items, next_cursor) = fetch_answers_for_user(conn, &user_id, before, limit)?;
            Ok(WallResponse { items, next_cursor })
        })
        .await?;

    Ok(Json(response))
}

pub async fn ask_question(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    Path(handle): Path<String>,
    payload: ApiJson<AskReq>,
) -> Result<Response, ApiError> {
    let req = json_payload(payload)?;

    // Honeypot: bots that fill the hidden field get a believable success and
    // nothing is stored.
    if !req.website.trim().is_empty() {
        return Ok(json_response(StatusCode::OK, &json!({ "ok": true })));
    }

    let body = validate_question(&req.body).map_err(|msg| ApiError::validation("body", msg))?;
    let handle = handle.trim().to_ascii_lowercase();

    let short_key = state.limiter.hash_key(&["ask:ip:10m", &ip]);
    if let Err(retry) = state.limiter.check(short_key, 5, Duration::from_secs(600)) {
        return Err(ApiError::too_many(
            retry,
            format!(
                "You've sent a lot of questions from here. Take a breather and try again in {}.",
                human_retry(retry)
            ),
        ));
    }

    let day_key = state.limiter.hash_key(&["ask:ip:day", &ip]);
    if let Err(retry) = state
        .limiter
        .check(day_key, 20, Duration::from_secs(86_400))
    {
        return Err(ApiError::too_many(
            retry,
            format!(
                "You've hit today's question limit from this connection. Come back in {}.",
                human_retry(retry)
            ),
        ));
    }

    let target_key = state.limiter.hash_key(&["ask:target", &handle]);
    if let Err(retry) = state
        .limiter
        .check(target_key, 60, Duration::from_secs(3600))
    {
        return Err(ApiError::too_many(
            retry,
            format!(
                "This page is getting a lot of questions right now. Try again in {}.",
                human_retry(retry)
            ),
        ));
    }

    let id = new_id();
    let now = now_ms();
    let handle_for_db = handle;
    state
        .db
        .run(move |conn| {
            let Some((user_id, profile)) = find_profile(conn, &handle_for_db)? else {
                return Err(ApiError::not_found("That page doesn't exist (yet)."));
            };
            if !profile.accepting {
                return Err(ApiError::forbidden(
                    "not_accepting",
                    format!(
                        "{} has paused new questions. Check back later.",
                        profile.display_name
                    ),
                ));
            }
            conn.execute(
                "INSERT INTO questions (id, user_id, body, status, created_at) VALUES (?1, ?2, ?3, 'pending', ?4)",
                params![id, user_id, body, now],
            )?;
            Ok(())
        })
        .await?;

    Ok(json_response(StatusCode::CREATED, &json!({ "ok": true })))
}

pub async fn wall(
    State(state): State<AppState>,
    Query(query): Query<PageQuery>,
) -> Result<Json<WallResponse>, ApiError> {
    let before = parse_before(query.before.as_deref())?;
    let limit = parse_limit(query.limit.as_deref(), 12, 50);
    let response = state
        .db
        .run(move |conn| {
            let (items, next_cursor) = fetch_wall(conn, before, limit)?;
            Ok(WallResponse { items, next_cursor })
        })
        .await?;
    Ok(Json(response))
}

pub async fn health(State(state): State<AppState>) -> Response {
    let version = env!("CARGO_PKG_VERSION");
    let db_ok = state
        .db
        .run(|conn| {
            conn.query_row("SELECT 1", [], |row| row.get::<_, i64>(0))?;
            Ok(())
        })
        .await
        .is_ok();

    if db_ok {
        json_response(
            StatusCode::OK,
            &json!({ "ok": true, "version": version, "db": "ok" }),
        )
    } else {
        json_response(
            StatusCode::SERVICE_UNAVAILABLE,
            &json!({ "ok": false, "version": version, "db": "error" }),
        )
    }
}
