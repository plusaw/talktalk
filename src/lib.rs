pub mod auth;
pub mod config;
pub mod db;
pub mod error;
pub mod handlers;
pub mod models;
pub mod rate_limit;
pub mod web;

use std::{sync::Arc, time::Duration};

use axum::{
    extract::{Request, State},
    http::{header, HeaderMap, HeaderValue, Method},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{delete, get, patch, post},
    Router,
};
use tower_http::{
    compression::CompressionLayer,
    limit::RequestBodyLimitLayer,
    timeout::TimeoutLayer,
    trace::{DefaultMakeSpan, DefaultOnResponse, TraceLayer},
};
use tracing::Level;

use crate::{config::Config, db::Db, error::ApiError, rate_limit::RateLimiter};

#[derive(Clone)]
pub struct AppState {
    pub db: Db,
    pub config: Arc<Config>,
    pub limiter: Arc<RateLimiter>,
}

impl AppState {
    pub fn new(config: Config) -> Result<Self, ApiError> {
        let db = Db::open(&config.database_path)?;
        if config.seed_demo && db.seed_demo_if_empty()? {
            tracing::info!("seeded demo profile @demo");
        }
        let limiter = Arc::new(RateLimiter::new(config.rate_limit_disabled));
        Ok(Self {
            db,
            config: Arc::new(config),
            limiter,
        })
    }
}

pub fn build_router(state: AppState) -> Router {
    let api = Router::new()
        .route("/health", get(handlers::public::health))
        .route("/auth/register", post(handlers::auth::register))
        .route("/auth/login", post(handlers::auth::login))
        .route("/auth/logout", post(handlers::auth::logout))
        .route("/auth/me", get(handlers::auth::me))
        .route("/me", patch(handlers::owner::update_me))
        .route("/inbox", get(handlers::owner::inbox))
        .route(
            "/questions/{id}/answer",
            post(handlers::owner::answer_question),
        )
        .route("/questions/{id}", delete(handlers::owner::delete_question))
        .route("/profiles/{handle}", get(handlers::public::get_profile))
        .route(
            "/profiles/{handle}/answers",
            get(handlers::public::get_profile_answers),
        )
        .route(
            "/profiles/{handle}/questions",
            post(handlers::public::ask_question),
        )
        .route("/wall", get(handlers::public::wall))
        .with_state(state.clone())
        .layer(middleware::from_fn_with_state(state.clone(), csrf_guard))
        .layer(RequestBodyLimitLayer::new(16 * 1024));

    Router::new()
        .nest("/api", api)
        .route("/assets/{*path}", get(web::asset))
        .route("/og.png", get(web::og_png))
        .route("/robots.txt", get(web::robots))
        .route("/sitemap.xml", get(web::sitemap))
        .fallback(web::spa_fallback)
        .with_state(state.clone())
        .layer(CompressionLayer::new())
        .layer(TimeoutLayer::with_status_code(
            axum::http::StatusCode::REQUEST_TIMEOUT,
            Duration::from_secs(15),
        ))
        .layer(
            TraceLayer::new_for_http()
                .make_span_with(DefaultMakeSpan::new().level(Level::INFO))
                .on_response(DefaultOnResponse::new().level(Level::INFO)),
        )
        .layer(middleware::from_fn_with_state(state, security_headers))
}

fn header_first<'a>(headers: &'a HeaderMap, name: &str) -> Option<&'a str> {
    headers
        .get(name)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.split(',').next())
        .map(str::trim)
        .filter(|value| !value.is_empty())
}

fn effective_host(headers: &HeaderMap, trust_proxy: bool) -> Option<String> {
    if trust_proxy {
        if let Some(host) = header_first(headers, "x-forwarded-host") {
            return Some(host.to_ascii_lowercase());
        }
    }
    headers
        .get(header::HOST)
        .and_then(|value| value.to_str().ok())
        .map(|value| value.trim().to_ascii_lowercase())
        .filter(|value| !value.is_empty())
}

/// Blocks cross-site browser mutations. Requests without browser metadata
/// (curl, server-to-server) pass through; the session cookie is SameSite=Lax.
async fn csrf_guard(State(state): State<AppState>, request: Request, next: Next) -> Response {
    let method = request.method().clone();
    if matches!(
        method,
        Method::POST | Method::PATCH | Method::PUT | Method::DELETE
    ) {
        let headers = request.headers();

        if let Some(site) = header_first(headers, "sec-fetch-site") {
            if !site.eq_ignore_ascii_case("same-origin") && !site.eq_ignore_ascii_case("none") {
                return ApiError::forbidden(
                    "cross_site_request",
                    "That request came from another site and was blocked.",
                )
                .into_response();
            }
        }

        if let Some(origin) = header_first(headers, "origin") {
            let origin_host = origin
                .split_once("://")
                .map(|(_, rest)| rest)
                .unwrap_or("")
                .split('/')
                .next()
                .unwrap_or("")
                .to_ascii_lowercase();
            let host = effective_host(headers, state.config.trust_proxy).unwrap_or_default();
            if origin_host.is_empty() || host.is_empty() || origin_host != host {
                return ApiError::forbidden(
                    "cross_site_request",
                    "That request came from another site and was blocked.",
                )
                .into_response();
            }
        }
    }

    next.run(request).await
}

const CSP: &str = "default-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data:; font-src 'self'; connect-src 'self'; frame-ancestors 'none'; base-uri 'self'; form-action 'self'";

async fn security_headers(State(state): State<AppState>, request: Request, next: Next) -> Response {
    let mut response = next.run(request).await;
    let headers = response.headers_mut();

    headers
        .entry(header::CONTENT_SECURITY_POLICY)
        .or_insert(HeaderValue::from_static(CSP));
    headers
        .entry(header::X_CONTENT_TYPE_OPTIONS)
        .or_insert(HeaderValue::from_static("nosniff"));
    headers
        .entry(header::X_FRAME_OPTIONS)
        .or_insert(HeaderValue::from_static("DENY"));
    headers
        .entry(header::REFERRER_POLICY)
        .or_insert(HeaderValue::from_static("same-origin"));
    headers
        .entry(header::HeaderName::from_static("permissions-policy"))
        .or_insert(HeaderValue::from_static(
            "camera=(), microphone=(), geolocation=(), payment=(), usb=()",
        ));
    headers
        .entry(header::HeaderName::from_static(
            "cross-origin-opener-policy",
        ))
        .or_insert(HeaderValue::from_static("same-origin"));

    if state.config.public_url.starts_with("https://") {
        headers
            .entry(header::STRICT_TRANSPORT_SECURITY)
            .or_insert(HeaderValue::from_static(
                "max-age=31536000; includeSubDomains",
            ));
    }

    response
}
