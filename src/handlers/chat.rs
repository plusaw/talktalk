use std::time::Duration;

use axum::{
    extract::{Query, State},
    http::{
        header::{self, RETRY_AFTER},
        HeaderMap, HeaderValue, StatusCode,
    },
    response::{IntoResponse, Response},
};
use serde::{Deserialize, Serialize};

use crate::{
    auth::request_is_https,
    error::ApiError,
    handlers::{json_response, json_with_cookie},
    rate_limit::human_retry,
    rooms::{country_from_headers, normalize_country, session_cookie, RoomState},
    AppState,
};

#[derive(Debug, Default, Deserialize)]
pub struct RoomQuery {
    pub after: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct MessageReq {
    #[serde(default)]
    pub body: String,
    #[serde(default)]
    pub country: Option<String>,
    #[serde(default)]
    pub after: Option<u64>,
}

#[derive(Debug, Deserialize)]
pub struct CountryReq {
    #[serde(default)]
    pub country: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct OkResponse {
    ok: bool,
}

fn clean_body(raw: &str) -> Result<String, ApiError> {
    let cleaned: String = raw
        .chars()
        .filter(|c| !c.is_control() || *c == '\n' || *c == '\t')
        .collect();
    let body = cleaned.trim().to_string();
    let len = body.chars().count();
    if len < 1 {
        return Err(ApiError::validation(
            "body",
            "Say something before sending.",
        ));
    }
    if len > 500 {
        return Err(ApiError::validation(
            "body",
            "Keep it under 500 characters.",
        ));
    }
    Ok(body)
}

fn country(headers: &HeaderMap, hint: Option<&str>) -> String {
    country_from_headers(headers)
        .filter(|code| code != "XX")
        .or_else(|| hint.map(normalize_country))
        .unwrap_or_else(|| "XX".to_string())
}

fn cursor(raw: Option<String>) -> u64 {
    raw.and_then(|value| value.parse().ok()).unwrap_or(0)
}

/// Wrap a room state with the anonymous cookie when this is a first visit.
fn with_session(
    state: &AppState,
    headers: &HeaderMap,
    sid: &str,
    cookie: Option<String>,
    payload: RoomState,
) -> Response {
    let _ = sid;
    match cookie {
        Some(value) => {
            let secure = request_is_https(headers, state);
            json_with_cookie(StatusCode::OK, &payload, &session_cookie(&value, secure))
        }
        None => json_response(StatusCode::OK, &payload),
    }
}

/// Poll for a partner and for new messages. A first call enqueues the visitor,
/// so chat begins immediately with no landing page.
pub async fn enter(
    State(state): State<AppState>,
    Query(query): Query<RoomQuery>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    let (sid, cookie) = state.rooms.session(&headers);
    let visitor_country = country(&headers, None);
    let payload = state
        .rooms
        .enter(&sid, &visitor_country, cursor(query.after));
    Ok(with_session(&state, &headers, &sid, cookie, payload))
}

pub async fn send(
    State(state): State<AppState>,
    headers: HeaderMap,
    axum::Json(req): axum::Json<MessageReq>,
) -> Result<Response, ApiError> {
    let body = clean_body(&req.body)?;
    let (sid, cookie) = state.rooms.session(&headers);

    if let Err(retry) = state
        .limiter
        .check(state.rooms.rate_key(&sid), 12, Duration::from_secs(60))
    {
        let mut response = ApiError::new(
            StatusCode::TOO_MANY_REQUESTS,
            "rate_limited",
            format!("Slow down a little. Try again in {}.", human_retry(retry)),
        )
        .into_response();
        if let Ok(value) = HeaderValue::from_str(&retry.to_string()) {
            response.headers_mut().insert(RETRY_AFTER, value);
        }
        return Ok(response);
    }

    let Some(payload) = state.rooms.send(&sid, &body, req.after.unwrap_or(0)) else {
        return Err(ApiError::conflict(
            "You are not connected to anyone right now.",
        ));
    };
    Ok(with_session(&state, &headers, &sid, cookie, payload))
}

pub async fn next(
    State(state): State<AppState>,
    headers: HeaderMap,
    axum::Json(req): axum::Json<CountryReq>,
) -> Result<Response, ApiError> {
    let (sid, cookie) = state.rooms.session(&headers);
    let visitor_country = country(&headers, req.country.as_deref());
    let payload = state.rooms.next(&sid, &visitor_country);
    Ok(with_session(&state, &headers, &sid, cookie, payload))
}

pub async fn leave(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    let (sid, cookie) = state.rooms.session(&headers);
    state.rooms.leave(&sid);
    let mut response = json_response(StatusCode::OK, &OkResponse { ok: true });
    if let Some(value) = cookie {
        let secure = request_is_https(&headers, &state);
        if let Ok(header_value) = HeaderValue::from_str(&session_cookie(&value, secure)) {
            response
                .headers_mut()
                .insert(header::SET_COOKIE, header_value);
        }
    }
    Ok(response)
}
