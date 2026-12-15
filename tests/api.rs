use axum::{
    body::Body,
    http::{HeaderMap, Method, Request, StatusCode},
    Router,
};
use serde_json::{json, Value};
use talktalk::{build_router, config::Config, AppState};
use tower::ServiceExt;

struct TestApp {
    app: Router,
}

fn test_app(rate_limit_disabled: bool) -> TestApp {
    let mut config = Config::for_tests();
    config.rate_limit_disabled = rate_limit_disabled;
    let state = AppState::new(config).expect("app state");
    TestApp {
        app: build_router(state),
    }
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
async fn chat_opens_immediately_with_no_account_or_glass() {
    let TestApp { app, .. } = test_app(true);

    let (status, _, bytes) = call(&app, Method::GET, "/", None, None, &[]).await;
    assert_eq!(status, StatusCode::OK);
    let html = text(&bytes);
    assert!(html.contains("<title>talktalk — random 1-on-1 chat</title>"));
    assert!(html.contains("Finding someone"));
    assert!(html.contains("composer-input"));
    let lower = html.to_ascii_lowercase();
    assert!(!lower.contains("grilled"));
    assert!(!lower.contains("password"));
    assert!(!lower.contains("glass"));
    assert!(!lower.contains("landing"));

    for path in [
        "/api/auth/me",
        "/api/auth/login",
        "/api/auth/register",
        "/api/chat/messages",
        "/api/presence",
    ] {
        let (status, _, _) = call(&app, Method::GET, path, None, None, &[]).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{path} should not exist");
    }
}

#[tokio::test]
async fn two_visitors_are_matched_and_messages_stay_between_them() {
    let TestApp { app, .. } = test_app(true);

    // First visitor joins: no landing page, no click needed.
    let (status, headers, bytes) = call(
        &app,
        Method::GET,
        "/api/room",
        None,
        None,
        &[("cf-ipcountry", "ID")],
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let cookie_a = session_cookie(&headers);
    let first = parse(&bytes);
    assert_eq!(first["status"], "searching");

    // Second visitor arrives from another country and pairs instantly.
    let (status, headers, bytes) = call(
        &app,
        Method::GET,
        "/api/room",
        None,
        None,
        &[("cf-ipcountry", "US")],
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let cookie_b = session_cookie(&headers);
    let second = parse(&bytes);
    assert_eq!(second["status"], "matched");
    assert_eq!(second["partner"]["country"], "ID");

    // Third visitor waits; they are not part of the conversation.
    let (_, headers, _) = call(&app, Method::GET, "/api/room", None, None, &[]).await;
    let cookie_c = session_cookie(&headers);

    let a = parse(
        &call(&app, Method::GET, "/api/room", None, Some(&cookie_a), &[])
            .await
            .2,
    );
    assert_eq!(a["status"], "matched");
    assert_eq!(a["partner"]["country"], "US");

    let sent = parse(
        &call(
            &app,
            Method::POST,
            "/api/room/message",
            Some(json!({ "body": "hello stranger", "after": 0 })),
            Some(&cookie_a),
            &[],
        )
        .await
        .2,
    );
    assert_eq!(sent["messages"][0]["body"], "hello stranger");
    assert_eq!(sent["messages"][0]["mine"], true);

    let b = parse(
        &call(&app, Method::GET, "/api/room", None, Some(&cookie_b), &[])
            .await
            .2,
    );
    assert_eq!(b["messages"][0]["body"], "hello stranger");
    assert_eq!(b["messages"][0]["mine"], false);
    assert_eq!(b["messages"][0]["country"], "ID");

    let c = parse(
        &call(&app, Method::GET, "/api/room", None, Some(&cookie_c), &[])
            .await
            .2,
    );
    assert!(c["messages"].as_array().unwrap().is_empty());
}

#[tokio::test]
async fn new_stranger_frees_the_previous_pair() {
    let TestApp { app, .. } = test_app(true);
    let (_, h1, _) = call(&app, Method::GET, "/api/room", None, None, &[]).await;
    let a = session_cookie(&h1);
    let (_, h2, _) = call(&app, Method::GET, "/api/room", None, None, &[]).await;
    let b = session_cookie(&h2);
    assert_eq!(
        parse(
            &call(&app, Method::GET, "/api/room", None, Some(&b), &[])
                .await
                .2
        )["status"],
        "matched"
    );

    let next = parse(
        &call(
            &app,
            Method::POST,
            "/api/room/next",
            Some(json!({})),
            Some(&a),
            &[],
        )
        .await
        .2,
    );
    assert_eq!(next["status"], "searching");
    let b_view = parse(
        &call(&app, Method::GET, "/api/room", None, Some(&b), &[])
            .await
            .2,
    );
    assert_eq!(b_view["status"], "searching");
    assert_eq!(b_view["notice"], "stranger_left");

    // A later visitor pairs with the freed person.
    let (_, h3, _) = call(&app, Method::GET, "/api/room", None, None, &[]).await;
    let c = session_cookie(&h3);
    let paired = parse(
        &call(&app, Method::GET, "/api/room", None, Some(&c), &[])
            .await
            .2,
    );
    assert_eq!(paired["status"], "matched");
}

#[tokio::test]
async fn leaving_notifies_the_other_person() {
    let TestApp { app, .. } = test_app(true);
    let (_, h1, _) = call(&app, Method::GET, "/api/room", None, None, &[]).await;
    let a = session_cookie(&h1);
    let (_, h2, _) = call(&app, Method::GET, "/api/room", None, None, &[]).await;
    let b = session_cookie(&h2);
    let (status, _, _) = call(&app, Method::POST, "/api/room/leave", None, Some(&a), &[]).await;
    assert_eq!(status, StatusCode::OK);
    let view = parse(
        &call(&app, Method::GET, "/api/room", None, Some(&b), &[])
            .await
            .2,
    );
    assert_eq!(view["status"], "searching");
    assert_eq!(view["notice"], "stranger_left");
}

#[tokio::test]
async fn rejects_empty_messages_and_cross_site_posts() {
    let TestApp { app, .. } = test_app(true);
    let (_, headers, _) = call(&app, Method::GET, "/api/room", None, None, &[]).await;
    let cookie = session_cookie(&headers);
    let (status, _, _) = call(
        &app,
        Method::POST,
        "/api/room/message",
        Some(json!({ "body": "   " })),
        Some(&cookie),
        &[],
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    let (status, _, _) = call(
        &app,
        Method::POST,
        "/api/room/next",
        Some(json!({})),
        Some(&cookie),
        &[("origin", "https://evil.example")],
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn security_headers_hashed_assets_and_meta() {
    let TestApp { app, .. } = test_app(true);
    let (status, headers, bytes) = call(&app, Method::GET, "/", None, None, &[]).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        headers.get("content-security-policy").unwrap(),
        "default-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data:; font-src 'self'; connect-src 'self'; frame-ancestors 'none'; base-uri 'self'; form-action 'self'"
    );
    assert!(headers.get("x-content-type-options").is_some());
    let html = text(&bytes);
    assert!(html.contains("/assets/styles.css?v="));
    assert!(html.contains("/assets/app.js?v="));
    assert!(!html.contains("glass.js"));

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

    let (status, _, bytes) = call(&app, Method::GET, "/privacy", None, None, &[]).await;
    assert_eq!(status, StatusCode::OK);
    assert!(text(&bytes).contains("<title>Privacy — talktalk</title>"));
    let (status, _, bytes) = call(&app, Method::GET, "/robots.txt", None, None, &[]).await;
    assert_eq!(status, StatusCode::OK);
    assert!(text(&bytes).contains("Disallow: /api/"));
}
