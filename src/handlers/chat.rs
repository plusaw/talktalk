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
    auth::{hash_token, request_is_https},
    db::ChatMessage,
    error::ApiError,
    handlers::{json_response, json_with_cookie, parse_before, parse_limit},
    presence::{country_from_headers, normalize_country, session_cookie},
    rate_limit::human_retry,
    AppState,
};

#[derive(Debug, Default, Deserialize)]
pub struct MessageQuery {
    pub before: Option<String>,
    pub limit: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct MessageReq {
    #[serde(default)]
    pub body: String,
    #[serde(default)]
    pub country: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct PingReq {
    #[serde(default)]
    pub country: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MessagesResponse {
    pub messages: Vec<ChatMessage>,
    pub has_more: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PresenceResponse {
    pub countries: Vec<crate::presence::CountryCount>,
    pub total: usize,
    pub you: String,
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

pub async fn list_messages(
    State(state): State<AppState>,
    Query(query): Query<MessageQuery>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    let before = parse_before(query.before.as_deref())?;
    let limit = parse_limit(query.limit.as_deref(), 50, 100) as u32;
    let (sid, _) = state.presence.session(&headers);
    let (messages, has_more) = state
        .db
        .list_messages(before, limit, Some(hash_token(&sid)))
        .await?;
    Ok(json_response(
        StatusCode::OK,
        &MessagesResponse { messages, has_more },
    ))
}

pub async fn post_message(
    State(state): State<AppState>,
    headers: HeaderMap,
    axum::Json(req): axum::Json<MessageReq>,
) -> Result<Response, ApiError> {
    let body = clean_body(&req.body)?;
    let (sid, new_cookie) = state.presence.session(&headers);
    let country = country(&headers, req.country.as_deref());

    if let Err(retry) =
        state
            .limiter
            .check(state.presence.rate_key(&sid), 12, Duration::from_secs(60))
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

    let message = state
        .db
        .insert_message(&body, &country, &hash_token(&sid), false)
        .await?;
    state.presence.ping(&sid, &country);

    let mut response = json_response(StatusCode::CREATED, &message);
    if let Some(cookie) = new_cookie {
        let secure = request_is_https(&headers, &state);
        if let Ok(value) = HeaderValue::from_str(&session_cookie(&cookie, secure)) {
            response.headers_mut().insert(header::SET_COOKIE, value);
        }
    }
    Ok(response)
}

pub async fn presence(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    let (countries, total) = state.presence.snapshot();
    Ok(json_response(
        StatusCode::OK,
        &PresenceResponse {
            countries,
            total,
            you: country(&headers, None),
        },
    ))
}

pub async fn ping(
    State(state): State<AppState>,
    headers: HeaderMap,
    axum::Json(req): axum::Json<PingReq>,
) -> Result<Response, ApiError> {
    let (sid, new_cookie) = state.presence.session(&headers);
    let country = country(&headers, req.country.as_deref());
    state.presence.ping(&sid, &country);
    let (countries, total) = state.presence.snapshot();
    let payload = PresenceResponse {
        countries,
        total,
        you: country.clone(),
    };
    if let Some(cookie) = new_cookie {
        let secure = request_is_https(&headers, &state);
        Ok(json_with_cookie(
            StatusCode::OK,
            &payload,
            &session_cookie(&cookie, secure),
        ))
    } else {
        Ok(json_response(StatusCode::OK, &payload))
    }
}
