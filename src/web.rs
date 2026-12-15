use std::sync::OnceLock;

use axum::{
    body::Body,
    extract::{OriginalUri, Path, RawQuery, State},
    http::{header, HeaderMap, Method, StatusCode},
    response::{IntoResponse, Response},
};
use rust_embed::RustEmbed;
use sha2::{Digest, Sha256};

use crate::{db::find_profile, error::ApiError, AppState};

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
        "User-agent: *\nAllow: /\nDisallow: /inbox\nDisallow: /api/\nSitemap: {}/sitemap.xml\n",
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
    let handles = match state
        .db
        .run(|conn| {
            let mut stmt =
                conn.prepare("SELECT handle FROM users ORDER BY created_at ASC LIMIT 5000")?;
            let rows = stmt.query_map([], |row| row.get::<_, String>(0))?;
            let handles = rows.collect::<Result<Vec<_>, _>>()?;
            Ok(handles)
        })
        .await
    {
        Ok(handles) => handles,
        Err(_) => return StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    };

    let base = &state.config.public_url;
    let mut xml = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<urlset xmlns=\"http://www.sitemaps.org/schemas/sitemap/0.9\">\n",
    );
    for path in ["/", "/wall", "/join", "/privacy"] {
        xml.push_str(&format!(
            "  <url><loc>{}{}</loc></url>\n",
            escape_html(base),
            path
        ));
    }
    for handle in handles {
        xml.push_str(&format!(
            "  <url><loc>{}/u/{}</loc></url>\n",
            escape_html(base),
            escape_html(&handle)
        ));
    }
    xml.push_str("</urlset>\n");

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

const DEFAULT_TITLE: &str = "TalkTalk — Get grilled. Stay anonymous.";
const DEFAULT_DESC: &str =
    "Anonymous questions. Public answers. Zero clout. Claim your page and let people ask you anything — no names, no accounts, no trace.";

async fn build_meta(state: &AppState, path: &str) -> Meta {
    if let Some(rest) = path.strip_prefix("/u/") {
        let mut segments = rest.split('/');
        let handle = segments.next().unwrap_or("").trim().to_ascii_lowercase();
        let has_extra = segments.next().is_some();
        if !handle.is_empty() && !has_extra {
            let handle_for_db = handle.clone();
            if let Ok(Some((_, profile))) = state
                .db
                .run(move |conn| find_profile(conn, &handle_for_db))
                .await
            {
                let description = if profile.bio.trim().is_empty() {
                    format!(
                        "Ask {} anything anonymously. No account, no name, no trace.",
                        profile.display_name
                    )
                } else {
                    profile.bio.clone()
                };
                return Meta {
                    status: StatusCode::OK,
                    title: format!("{} (@{}) — TalkTalk", profile.display_name, profile.handle),
                    description,
                    canonical_path: format!("/u/{}", profile.handle),
                };
            }
        }
        return Meta {
            status: StatusCode::NOT_FOUND,
            title: "Page not found — TalkTalk".into(),
            description: DEFAULT_DESC.into(),
            canonical_path: "/".into(),
        };
    }

    let (status, title, description, canonical_path) = match path {
        "/" => (
            StatusCode::OK,
            DEFAULT_TITLE.to_string(),
            DEFAULT_DESC.to_string(),
            "/".to_string(),
        ),
        "/wall" => (
            StatusCode::OK,
            "The Wall — TalkTalk".to_string(),
            "The latest anonymous questions and public answers from TalkTalk.".to_string(),
            "/wall".to_string(),
        ),
        "/join" => (
            StatusCode::OK,
            "Claim your page — TalkTalk".to_string(),
            "Grab your link and start getting grilled. No email needed.".to_string(),
            "/join".to_string(),
        ),
        "/login" => (
            StatusCode::OK,
            "Sign in — TalkTalk".to_string(),
            "Back to your inbox.".to_string(),
            "/login".to_string(),
        ),
        "/inbox" => (
            StatusCode::OK,
            "Your inbox — TalkTalk".to_string(),
            "Read anonymous questions and answer on your terms.".to_string(),
            "/inbox".to_string(),
        ),
        "/privacy" => (
            StatusCode::OK,
            "Privacy — TalkTalk".to_string(),
            "What TalkTalk stores (very little) and what it never asks for.".to_string(),
            "/privacy".to_string(),
        ),
        _ => (
            StatusCode::NOT_FOUND,
            "Page not found — TalkTalk".to_string(),
            DEFAULT_DESC.to_string(),
            "/".to_string(),
        ),
    };
    Meta {
        status,
        title,
        description,
        canonical_path,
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
