use axum::{
    body::Body,
    http::{HeaderMap, Method, Request, StatusCode},
    Router,
};
use serde_json::{json, Value};
use talktalk::{build_router, config::Config, AppState};
use tempfile::NamedTempFile;
use tower::ServiceExt;

struct TestApp {
    app: Router,
    _tmp: NamedTempFile,
}

fn test_app(rate_limit_disabled: bool) -> TestApp {
    let tmp = NamedTempFile::new().expect("temp db file");
    let mut config = Config::for_tests(tmp.path().to_path_buf());
    config.rate_limit_disabled = rate_limit_disabled;
    let state = AppState::new(config).expect("app state");
    let app = build_router(state);
    TestApp { app, _tmp: tmp }
}

async fn call(
    app: &Router,
    method: Method,
    uri: &str,
    body: Option<Value>,
    cookie: Option<&str>,
    extra_headers: &[(&str, &str)],
) -> (StatusCode, HeaderMap, Vec<u8>) {
    let mut builder = Request::builder().method(method).uri(uri);
    if let Some(cookie) = cookie {
        builder = builder.header("cookie", cookie);
    }
    for (name, value) in extra_headers {
        builder = builder.header(*name, *value);
    }
    let body = match body {
        Some(value) => {
            builder = builder.header("content-type", "application/json");
            Body::from(value.to_string())
        }
        None => Body::empty(),
    };
    let response = app
        .clone()
        .oneshot(builder.body(body).expect("request"))
        .await
        .expect("response");
    let status = response.status();
    let headers = response.headers().clone();
    let bytes = axum::body::to_bytes(response.into_body(), 2_000_000)
        .await
        .expect("body")
        .to_vec();
    (status, headers, bytes)
}

fn parse(bytes: &[u8]) -> Value {
    serde_json::from_slice(bytes)
        .unwrap_or_else(|err| panic!("invalid json ({err}): {}", String::from_utf8_lossy(bytes)))
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

fn session_cookie(headers: &HeaderMap) -> String {
    headers
        .get("set-cookie")
        .expect("set-cookie header")
        .to_str()
        .unwrap()
        .split(';')
        .next()
        .unwrap()
        .to_string()
}

#[tokio::test]
async fn chat_is_open_immediately_and_has_no_accounts() {
    let TestApp { app, .. } = test_app(true);

    let (status, _, bytes) = call(&app, Method::GET, "/", None, None, &[]).await;
    assert_eq!(status, StatusCode::OK);
    let html = text(&bytes);
    assert!(html.contains("<title>talktalk — anonymous chat</title>"));
    assert!(html.contains("opening the room"));
    assert!(!html.to_ascii_lowercase().contains("grilled"));
    assert!(!html.to_ascii_lowercase().contains("password"));

    for path in [
        "/api/auth/me",
        "/api/auth/login",
        "/api/auth/register",
        "/api/profiles/demo",
    ] {
        let (status, _, _) = call(&app, Method::GET, path, None, None, &[]).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{path} should not exist");
    }
    let (status, _, _) = call(
        &app,
        Method::POST,
        "/api/auth/login",
        Some(json!({})),
        None,
        &[],
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn messages_presence_and_own_marking_roundtrip() {
    let TestApp { app, .. } = test_app(true);

    let (status, _, bytes) = call(
        &app,
        Method::GET,
        "/api/chat/messages?limit=50",
        None,
        None,
        &[],
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let page = parse(&bytes);
    assert_eq!(page["messages"].as_array().unwrap().len(), 3);
    assert_eq!(page["hasMore"], false);
    assert_eq!(page["messages"][0]["system"], true);

    let (status, headers, bytes) = call(
        &app,
        Method::POST,
        "/api/presence/ping",
        Some(json!({"country": "id"})),
        None,
        &[],
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let presence = parse(&bytes);
    assert_eq!(presence["you"], "ID");
    assert_eq!(presence["total"], 1);
    assert_eq!(presence["countries"][0]["country"], "ID");
    let cookie = session_cookie(&headers);
    assert!(cookie.starts_with("tt_sid="));

    let (status, _, bytes) = call(
        &app,
        Method::POST,
        "/api/chat/messages",
        Some(json!({"body": "  Halo dari Indonesia  ", "country": "id"})),
        Some(&cookie),
        &[],
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{}", text(&bytes));
    let message = parse(&bytes);
    assert_eq!(message["body"], "Halo dari Indonesia");
    assert_eq!(message["country"], "ID");
    assert_eq!(message["mine"], true);
    assert_eq!(message["system"], false);

    let (status, _, bytes) = call(
        &app,
        Method::GET,
        "/api/chat/messages",
        None,
        Some(&cookie),
        &[],
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let page = parse(&bytes);
    assert_eq!(page["messages"].as_array().unwrap().len(), 4);
    assert_eq!(page["messages"][3]["mine"], true);

    let (status, _, bytes) = call(&app, Method::GET, "/api/chat/messages", None, None, &[]).await;
    assert_eq!(status, StatusCode::OK);
    let page = parse(&bytes);
    assert_eq!(page["messages"][3]["mine"], false);

    let (status, _, bytes) = call(&app, Method::GET, "/api/presence", None, None, &[]).await;
    assert_eq!(status, StatusCode::OK);
    let presence = parse(&bytes);
    assert_eq!(presence["total"], 1);
    assert_eq!(presence["countries"][0]["count"], 1);
}

#[tokio::test]
async fn country_header_wins_over_browser_hint() {
    let TestApp { app, .. } = test_app(true);
    let (status, _, bytes) = call(
        &app,
        Method::POST,
        "/api/chat/messages",
        Some(json!({"body": "From the edge", "country": "id"})),
        None,
        &[("cf-ipcountry", "US")],
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(parse(&bytes)["country"], "US");

    let (status, _, bytes) = call(
        &app,
        Method::POST,
        "/api/chat/messages",
        Some(json!({"body": "Bad hint", "country": "T1"})),
        None,
        &[],
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(parse(&bytes)["country"], "XX");
}

#[tokio::test]
async fn validation_and_pagination() {
    let TestApp { app, .. } = test_app(true);

    let (status, _, bytes) = call(
        &app,
        Method::POST,
        "/api/chat/messages",
        Some(json!({"body": "   "})),
        None,
        &[],
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(parse(&bytes)["error"]["field"], "body");

    let long = "x".repeat(501);
    let (status, _, _) = call(
        &app,
        Method::POST,
        "/api/chat/messages",
        Some(json!({"body": long})),
        None,
        &[],
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);

    for index in 0..6 {
        let (status, _, _) = call(
            &app,
            Method::POST,
            "/api/chat/messages",
            Some(json!({"body": format!("message {index}")})),
            None,
            &[],
        )
        .await;
        assert_eq!(status, StatusCode::CREATED);
    }
    let (status, _, bytes) = call(
        &app,
        Method::GET,
        "/api/chat/messages?limit=2",
        None,
        None,
        &[],
    )
    .await;
    let page = parse(&bytes);
    assert_eq!(status, StatusCode::OK);
    assert_eq!(page["hasMore"], true);
    assert_eq!(page["messages"].as_array().unwrap().len(), 2);
    let first = page["messages"][0]["id"].as_i64().unwrap();
    let (status, _, older_bytes) = call(
        &app,
        Method::GET,
        &format!("/api/chat/messages?limit=2&before={first}"),
        None,
        None,
        &[],
    )
    .await;
    let older = parse(&older_bytes);
    assert_eq!(status, StatusCode::OK);
    assert!(older["messages"][0]["id"].as_i64().unwrap() < first);
}

#[tokio::test]
async fn rate_limit_kicks_in_after_twelve_messages() {
    let TestApp { app, .. } = test_app(false);
    let mut cookie = None;
    for index in 0..12 {
        let (status, headers, _) = call(
            &app,
            Method::POST,
            "/api/chat/messages",
            Some(json!({"body": format!("hi {index}")})),
            cookie.as_deref(),
            &[],
        )
        .await;
        assert_eq!(status, StatusCode::CREATED);
        if index == 0 {
            cookie = Some(session_cookie(&headers));
        }
    }
    let (status, headers, bytes) = call(
        &app,
        Method::POST,
        "/api/chat/messages",
        Some(json!({"body": "one too many"})),
        cookie.as_deref(),
        &[],
    )
    .await;
    assert_eq!(status, StatusCode::TOO_MANY_REQUESTS, "{}", text(&bytes));
    assert_eq!(parse(&bytes)["error"]["code"], "rate_limited");
    assert!(headers.get("retry-after").is_some());
}

#[tokio::test]
async fn security_headers_hashed_assets_and_meta() {
    let TestApp { app, .. } = test_app(true);
    let (status, headers, bytes) = call(&app, Method::GET, "/privacy", None, None, &[]).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(headers.get("x-content-type-options").unwrap(), "nosniff");
    assert_eq!(headers.get("x-frame-options").unwrap(), "DENY");
    assert_eq!(headers.get("referrer-policy").unwrap(), "same-origin");
    assert!(headers.get("content-security-policy").is_some());
    assert!(text(&bytes).contains("<title>Privacy — talktalk</title>"));

    let (status, _, bytes) = call(&app, Method::GET, "/", None, None, &[]).await;
    assert_eq!(status, StatusCode::OK);
    let html = text(&bytes);
    assert!(html.contains("/assets/styles.css?v="));
    assert!(html.contains("og:image"));

    let (status, headers, _) = call(
        &app,
        Method::GET,
        "/assets/styles.css?v=abc123",
        None,
        None,
        &[],
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        headers.get("cache-control").unwrap(),
        "public, max-age=31536000, immutable"
    );

    let (status, _, _) = call(&app, Method::GET, "/sitemap.xml", None, None, &[]).await;
    assert_eq!(status, StatusCode::OK);
    let (status, _, bytes) = call(&app, Method::GET, "/robots.txt", None, None, &[]).await;
    assert_eq!(status, StatusCode::OK);
    assert!(text(&bytes).contains("Disallow: /api/"));
}
