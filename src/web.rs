use std::sync::OnceLock;

use axum::{
    body::Body,
    extract::{OriginalUri, Path, RawQuery, State},
    http::{header, HeaderMap, Method, StatusCode},
    response::{IntoResponse, Response},
};
use rust_embed::RustEmbed;
use sha2::{Digest, Sha256};

use crate::{error::ApiError, AppState};

#[derive(RustEmbed)]
#[folder = "static/"]
struct Assets;

pub fn escape_html(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#x27;"),
            _ => out.push(ch),
        }
    }
    out
}

fn content_type_for(path: &str) -> &'static str {
    let lower = path.to_ascii_lowercase();
    if lower.ends_with(".js") {
        "text/javascript; charset=utf-8"
    } else if lower.ends_with(".css") {
        "text/css; charset=utf-8"
    } else if lower.ends_with(".svg") {
        "image/svg+xml"
    } else if lower.ends_with(".png") {
        "image/png"
    } else if lower.ends_with(".woff2") {
        "font/woff2"
    } else if lower.ends_with(".woff") {
        "font/woff"
    } else if lower.ends_with(".txt") {
        "text/plain; charset=utf-8"
    } else if lower.ends_with(".json") {
        "application/json; charset=utf-8"
    } else {
        "application/octet-stream"
    }
}

/// Short content hash of the hashed-URL assets. Changing any of them changes
/// the `?v=` query, which busts browser and CDN caches on the next deploy.
fn asset_version() -> &'static str {
    static VERSION: OnceLock<String> = OnceLock::new();
    VERSION.get_or_init(|| {
        let mut hasher = Sha256::new();
        for name in ["assets/app.js", "assets/styles.css", "assets/glass.js"] {
            if let Some(file) = Assets::get(name) {
                hasher.update(file.data.as_ref());
            }
        }
        hex::encode(hasher.finalize())[..10].to_string()
    })
}

fn cache_for(path: &str) -> &'static str {
    let lower = path.to_ascii_lowercase();
    if lower.ends_with(".woff2") || lower.ends_with(".woff") {
        "public, max-age=604800"
    } else if lower.ends_with(".png") || lower.ends_with(".svg") {
        "public, max-age=86400"
    } else {
        "no-cache"
    }
}

fn asset_response(path: &str, bytes: &[u8]) -> Response {
    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, content_type_for(path))
        .header(header::CACHE_CONTROL, cache_for(path))
        .body(Body::from(bytes.to_vec()))
        .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response())
}

fn immutable_asset_response(path: &str, bytes: &[u8]) -> Response {
    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, content_type_for(path))
        .header(header::CACHE_CONTROL, "public, max-age=31536000, immutable")
        .body(Body::from(bytes.to_vec()))
        .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response())
}

fn not_found_plain() -> Response {
    Response::builder()
        .status(StatusCode::NOT_FOUND)
        .header(header::CONTENT_TYPE, "text/plain; charset=utf-8")
        .body(Body::from("Not found"))
        .unwrap_or_else(|_| StatusCode::NOT_FOUND.into_response())
}

pub async fn asset(Path(path): Path<String>, RawQuery(query): RawQuery) -> Response {
    if path.is_empty()
        || path.contains("..")
        || path.starts_with('/')
        || path.contains('\\')
        || path.contains('\0')
    {
        return not_found_plain();
    }
    match Assets::get(&format!("assets/{path}")) {
        Some(file) => {
            let versioned = query
                .as_deref()
                .map(|q| q.split('&').any(|part| part.starts_with("v=")))
                .unwrap_or(false);
            if versioned {
                immutable_asset_response(&path, file.data.as_ref())
            } else {
                asset_response(&path, file.data.as_ref())
            }
        }
        None => not_found_plain(),
    }
}

pub async fn og_png() -> Response {
    match Assets::get("og.png") {
        Some(file) => Response::builder()
            .status(StatusCode::OK)
            .header(header::CONTENT_TYPE, "image/png")
            .header(header::CACHE_CONTROL, "public, max-age=86400")
            .body(Body::from(file.data.into_owned()))
            .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response()),
        None => not_found_plain(),
    }
}

pub async fn robots(State(state): State<AppState>) -> Response {
    let body = format!(
        "User-agent: *\nAllow: /\nDisallow: /api/\nSitemap: {}/sitemap.xml\n",
        state.config.public_url
    );
    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, "text/plain; charset=utf-8")
        .header(header::CACHE_CONTROL, "public, max-age=3600")
        .body(Body::from(body))
        .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response())
}

pub async fn sitemap(State(state): State<AppState>) -> Response {
    let base = &state.config.public_url;
    let xml = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<urlset xmlns=\"http://www.sitemaps.org/schemas/sitemap/0.9\">\n  <url><loc>{}/</loc></url>\n  <url><loc>{}/privacy</loc></url>\n</urlset>\n",
        escape_html(base),
        escape_html(base)
    );
    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, "application/xml; charset=utf-8")
        .header(header::CACHE_CONTROL, "public, max-age=3600")
        .body(Body::from(xml))
        .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response())
}

struct Meta {
    status: StatusCode,
    title: String,
    description: String,
    canonical_path: String,
}

const DEFAULT_TITLE: &str = "talktalk — anonymous chat";
const DEFAULT_DESC: &str =
    "No account. No name. Just people. Talk to strangers from around the world, anonymously, and see who's here right now.";

async fn build_meta(_state: &AppState, path: &str) -> Meta {
    if path == "/privacy" {
        return Meta {
            status: StatusCode::OK,
            title: "Privacy — talktalk".into(),
            description: "What talktalk stores (very little) and what it never asks for.".into(),
            canonical_path: "/privacy".into(),
        };
    }
    Meta {
        status: StatusCode::OK,
        title: DEFAULT_TITLE.to_string(),
        description: DEFAULT_DESC.to_string(),
        canonical_path: "/".into(),
    }
}

pub async fn spa_fallback(
    State(state): State<AppState>,
    OriginalUri(uri): OriginalUri,
    method: Method,
    _headers: HeaderMap,
) -> Response {
    let path = uri.path().to_string();

    if method != Method::GET && method != Method::HEAD {
        if path.starts_with("/api/") {
            return ApiError::not_found("Unknown API endpoint.").into_response();
        }
        return not_found_plain();
    }
    if path.starts_with("/api/") {
        return ApiError::not_found("Unknown API endpoint.").into_response();
    }
    if path.starts_with("/assets/") || path == "/favicon.ico" {
        return not_found_plain();
    }

    let Some(index_file) = Assets::get("index.html") else {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    };
    let template = String::from_utf8_lossy(index_file.data.as_ref()).into_owned();

    let meta = build_meta(&state, &path).await;
    let base = state.config.public_url.trim_end_matches('/');
    let canonical = format!("{base}{}", meta.canonical_path);
    let og_image = format!("{base}/og.png");

    let html = template
        .replace("{{TITLE}}", &escape_html(&meta.title))
        .replace("{{DESCRIPTION}}", &escape_html(&meta.description))
        .replace("{{CANONICAL}}", &escape_html(&canonical))
        .replace("{{OG_IMAGE}}", &escape_html(&og_image))
        .replace("{{ASSET_V}}", asset_version());

    Response::builder()
        .status(meta.status)
        .header(header::CONTENT_TYPE, "text/html; charset=utf-8")
        .header(header::CACHE_CONTROL, "no-cache")
        .body(Body::from(html))
        .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response())
}
