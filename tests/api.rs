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
    config.seed_demo = true;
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
    serde_json::from_slice(bytes).unwrap_or_else(|err| {
        panic!(
            "invalid json ({err}): {}",
            String::from_utf8_lossy(bytes)
                .chars()
                .take(400)
                .collect::<String>()
        )
    })
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

fn session_cookie(headers: &HeaderMap) -> String {
    let raw = headers
        .get("set-cookie")
        .expect("set-cookie header")
        .to_str()
        .unwrap();
    raw.split(';').next().unwrap().to_string()
}

async fn register(app: &Router, handle: &str, name: &str, password: &str) -> String {
    let (status, headers, bytes) = call(
        app,
        Method::POST,
        "/api/auth/register",
        Some(json!({"handle": handle, "display_name": name, "password": password})),
        None,
        &[("x-forwarded-for", "10.0.0.1")],
    )
    .await;
    assert_eq!(
        status,
        StatusCode::CREATED,
        "register failed: {}",
        text(&bytes)
    );
    session_cookie(&headers)
}

#[tokio::test]
async fn register_login_me_logout_flow() {
    let t = test_app(true);
    let app = &t.app;

    // Unauthenticated /me is rejected.
    let (status, _, bytes) = call(app, Method::GET, "/api/auth/me", None, None, &[]).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert_eq!(parse(&bytes)["error"]["code"], "unauthorized");

    // Register normalizes the handle and sets a hardened cookie.
    let (status, headers, bytes) = call(
        app,
        Method::POST,
        "/api/auth/register",
        Some(
            json!({"handle": "  Mira ", "display_name": "  Mira Chen ", "password": "password123"}),
        ),
        None,
        &[],
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let body = parse(&bytes);
    assert_eq!(body["user"]["handle"], "mira");
    assert_eq!(body["user"]["display_name"], "Mira Chen");
    assert_eq!(body["user"]["accepting"], true);
    assert_eq!(body["pending"], 0);
    assert_eq!(body["published"], 0);
    let raw_cookie = headers.get("set-cookie").unwrap().to_str().unwrap();
    assert!(raw_cookie.contains("HttpOnly"));
    assert!(raw_cookie.contains("SameSite=Lax"));
    let cookie = session_cookie(&headers);

    let (status, _, bytes) = call(app, Method::GET, "/api/auth/me", None, Some(&cookie), &[]).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(parse(&bytes)["user"]["handle"], "mira");

    // Logout revokes the session server-side.
    let (status, headers, _) = call(
        app,
        Method::POST,
        "/api/auth/logout",
        None,
        Some(&cookie),
        &[],
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    assert!(headers
        .get("set-cookie")
        .unwrap()
        .to_str()
        .unwrap()
        .contains("Max-Age=0"));
    let (status, _, _) = call(app, Method::GET, "/api/auth/me", None, Some(&cookie), &[]).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    // Wrong password is generic; login is case-insensitive on the handle.
    let (status, _, bytes) = call(
        app,
        Method::POST,
        "/api/auth/login",
        Some(json!({"handle": "MIRA", "password": "wrong-password"})),
        None,
        &[],
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert_eq!(parse(&bytes)["error"]["code"], "invalid_credentials");

    let (status, headers, _) = call(
        app,
        Method::POST,
        "/api/auth/login",
        Some(json!({"handle": "MIRA", "password": "password123"})),
        None,
        &[],
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let cookie2 = session_cookie(&headers);
    let (status, _, _) = call(app, Method::GET, "/api/auth/me", None, Some(&cookie2), &[]).await;
    assert_eq!(status, StatusCode::OK);

    // Duplicate, reserved, and invalid registrations.
    let (status, _, bytes) = call(
        app,
        Method::POST,
        "/api/auth/register",
        Some(json!({"handle": "mira", "display_name": "Other", "password": "password123"})),
        None,
        &[],
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(parse(&bytes)["error"]["code"], "conflict");

    let (status, _, bytes) = call(
        app,
        Method::POST,
        "/api/auth/register",
        Some(json!({"handle": "admin", "display_name": "Admin", "password": "password123"})),
        None,
        &[],
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(parse(&bytes)["error"]["field"], "handle");

    let (status, _, bytes) = call(
        app,
        Method::POST,
        "/api/auth/register",
        Some(json!({"handle": "ab", "display_name": "Ab", "password": "short"})),
        None,
        &[],
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(parse(&bytes)["error"]["field"], "handle");

    let (status, _, bytes) = call(
        app,
        Method::POST,
        "/api/auth/register",
        Some(json!({"handle": "shorty", "display_name": "Shorty", "password": "short"})),
        None,
        &[],
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(parse(&bytes)["error"]["field"], "password");
}

#[tokio::test]
async fn anonymous_ask_answer_publish_wall_delete() {
    let t = test_app(true);
    let app = &t.app;
    let owner = register(app, "mira", "Mira Chen", "password123").await;

    let (status, _, bytes) = call(
        app,
        Method::POST,
        "/api/profiles/mira/questions",
        Some(json!({"body": "  What is your   toxic trait?  "})),
        None,
        &[("x-forwarded-for", "203.0.113.10")],
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(parse(&bytes)["ok"], true);

    let (status, _, bytes) = call(
        app,
        Method::POST,
        "/api/profiles/mira/questions",
        Some(json!({"body": "Second question?"})),
        None,
        &[("x-forwarded-for", "203.0.113.10")],
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(parse(&bytes)["ok"], true);

    let (status, _, bytes) = call(app, Method::GET, "/api/profiles/mira", None, None, &[]).await;
    assert_eq!(status, StatusCode::OK);
    let profile = parse(&bytes);
    assert_eq!(profile["profile"]["published"], 0);
    assert_eq!(profile["answers"].as_array().unwrap().len(), 0);

    let (status, _, bytes) = call(
        app,
        Method::GET,
        "/api/inbox?status=pending",
        None,
        Some(&owner),
        &[],
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let inbox = parse(&bytes);
    assert_eq!(inbox["pending"], 2);
    assert_eq!(inbox["published"], 0);
    let items = inbox["items"].as_array().unwrap();
    assert_eq!(items.len(), 2);
    assert_eq!(items[0]["body"], "Second question?");
    assert_eq!(items[1]["body"], "What is your toxic trait?");
    assert!(items[0]["answer"].is_null());
    let answer_id = items[0]["id"].as_str().unwrap().to_string();
    let other_id = items[1]["id"].as_str().unwrap().to_string();

    let (status, _, bytes) = call(
        app,
        Method::POST,
        &format!("/api/questions/{answer_id}/answer"),
        Some(json!({"body": "  Answering   with emphasis. "})),
        Some(&owner),
        &[],
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let answered = parse(&bytes);
    assert_eq!(answered["status"], "answered");
    assert_eq!(answered["answer"], "Answering with emphasis.");
    assert!(answered["answered_at"].as_i64().is_some());

    // Public profile now shows the published Q&A.
    let (status, _, bytes) = call(app, Method::GET, "/api/profiles/mira", None, None, &[]).await;
    assert_eq!(status, StatusCode::OK);
    let profile = parse(&bytes);
    assert_eq!(profile["profile"]["published"], 1);
    assert_eq!(profile["answers"][0]["id"], answer_id.as_str());
    assert_eq!(profile["answers"][0]["answer"], "Answering with emphasis.");
    assert_eq!(profile["answers"][0]["profile"]["handle"], "mira");

    // The wall includes it, newest first.
    let (status, _, bytes) = call(app, Method::GET, "/api/wall?limit=20", None, None, &[]).await;
    assert_eq!(status, StatusCode::OK);
    let wall = parse(&bytes);
    assert_eq!(wall["items"][0]["id"], answer_id.as_str());

    // Cannot answer twice.
    let (status, _, _) = call(
        app,
        Method::POST,
        &format!("/api/questions/{answer_id}/answer"),
        Some(json!({"body": "Again"})),
        Some(&owner),
        &[],
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    // Delete pending and published items.
    let (status, _, _) = call(
        app,
        Method::DELETE,
        &format!("/api/questions/{other_id}"),
        None,
        Some(&owner),
        &[],
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);

    let (status, _, _) = call(
        app,
        Method::DELETE,
        &format!("/api/questions/{answer_id}"),
        None,
        Some(&owner),
        &[],
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);

    let (status, _, bytes) = call(app, Method::GET, "/api/profiles/mira", None, None, &[]).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(parse(&bytes)["profile"]["published"], 0);

    let (status, _, bytes) = call(app, Method::GET, "/api/wall?limit=20", None, None, &[]).await;
    assert_eq!(status, StatusCode::OK);
    let wall = parse(&bytes);
    assert!(wall["items"]
        .as_array()
        .unwrap()
        .iter()
        .all(|item| item["id"] != answer_id.as_str()));

    let (status, _, bytes) = call(
        app,
        Method::GET,
        "/api/inbox?status=nonsense",
        None,
        Some(&owner),
        &[],
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(parse(&bytes)["error"]["field"], "status");
}

#[tokio::test]
async fn ownership_pause_profile_edits_and_validation() {
    let t = test_app(true);
    let app = &t.app;
    let mira = register(app, "mira", "Mira", "password123").await;
    let sam = register(app, "sam", "Sam", "password123").await;

    let (status, _, _) = call(
        app,
        Method::POST,
        "/api/profiles/mira/questions",
        Some(json!({"body": "For Mira only"})),
        None,
        &[("x-forwarded-for", "203.0.113.20")],
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);

    let (_, _, bytes) = call(
        app,
        Method::GET,
        "/api/inbox?status=pending",
        None,
        Some(&mira),
        &[],
    )
    .await;
    let question_id = parse(&bytes)["items"][0]["id"]
        .as_str()
        .unwrap()
        .to_string();

    // Another owner cannot see, answer, or delete it.
    let (status, _, _) = call(
        app,
        Method::POST,
        &format!("/api/questions/{question_id}/answer"),
        Some(json!({"body": "Hijacked"})),
        Some(&sam),
        &[],
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    let (status, _, _) = call(
        app,
        Method::DELETE,
        &format!("/api/questions/{question_id}"),
        None,
        Some(&sam),
        &[],
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    let (status, _, _) = call(app, Method::GET, "/api/inbox", None, None, &[]).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    // Pausing rejects new questions with a clear error.
    let (status, _, bytes) = call(
        app,
        Method::PATCH,
        "/api/me",
        Some(json!({"accepting": false})),
        Some(&mira),
        &[],
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(parse(&bytes)["accepting"], false);

    let (status, _, bytes) = call(
        app,
        Method::POST,
        "/api/profiles/mira/questions",
        Some(json!({"body": "Are you there?"})),
        None,
        &[("x-forwarded-for", "203.0.113.21")],
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_eq!(parse(&bytes)["error"]["code"], "not_accepting");

    // Profile edits are validated and cleaned.
    let (status, _, bytes) = call(
        app,
        Method::PATCH,
        "/api/me",
        Some(json!({
            "accepting": true,
            "bio": "  Hello \n world  ",
            "prompt": "Ask me   anything.",
            "avatar": "🦋",
            "accent": "moss"
        })),
        Some(&mira),
        &[],
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let user = parse(&bytes);
    assert_eq!(user["bio"], "Hello world");
    assert_eq!(user["prompt"], "Ask me anything.");
    assert_eq!(user["avatar"], "🦋");
    assert_eq!(user["accent"], "moss");
    assert_eq!(user["accepting"], true);

    let (status, _, bytes) = call(
        app,
        Method::PATCH,
        "/api/me",
        Some(json!({"accent": "neon"})),
        Some(&mira),
        &[],
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(parse(&bytes)["error"]["field"], "accent");

    let (status, _, bytes) = call(
        app,
        Method::PATCH,
        "/api/me",
        Some(json!({"avatar": "nope"})),
        Some(&mira),
        &[],
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(parse(&bytes)["error"]["field"], "avatar");

    // Honeypot returns a believable success and stores nothing.
    let (status, _, bytes) = call(
        app,
        Method::POST,
        "/api/profiles/mira/questions",
        Some(json!({"body": "Buy my course", "website": "http://spam.example"})),
        None,
        &[("x-forwarded-for", "203.0.113.22")],
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(parse(&bytes)["ok"], true);

    let (_, _, bytes) = call(
        app,
        Method::GET,
        "/api/inbox?status=pending",
        None,
        Some(&mira),
        &[],
    )
    .await;
    assert_eq!(parse(&bytes)["pending"], 1);

    // Validation failures.
    for bad_body in [
        json!("x"),
        json!("a".repeat(281)),
        json!("1\n2\n3\n4\n5\n6\n7"),
    ] {
        let (status, _, bytes) = call(
            app,
            Method::POST,
            "/api/profiles/mira/questions",
            Some(json!({"body": bad_body})),
            None,
            &[("x-forwarded-for", "203.0.113.23")],
        )
        .await;
        assert_eq!(
            status,
            StatusCode::UNPROCESSABLE_ENTITY,
            "body should fail: {bad_body}"
        );
        assert_eq!(parse(&bytes)["error"]["field"], "body");
    }

    // Unknown profiles.
    let (status, _, _) = call(
        app,
        Method::POST,
        "/api/profiles/nobody/questions",
        Some(json!({"body": "Hello?"})),
        None,
        &[("x-forwarded-for", "203.0.113.24")],
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    let (status, _, _) = call(app, Method::GET, "/api/profiles/nobody", None, None, &[]).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn demo_profile_pagination_and_wall() {
    let t = test_app(true);
    let app = &t.app;

    let (status, _, bytes) = call(app, Method::GET, "/api/profiles/demo", None, None, &[]).await;
    assert_eq!(status, StatusCode::OK);
    let profile = parse(&bytes);
    assert_eq!(profile["profile"]["handle"], "demo");
    assert_eq!(profile["profile"]["display_name"], "Mira");
    assert_eq!(profile["profile"]["published"], 4);
    assert_eq!(profile["profile"]["accepting"], true);
    let answers = profile["answers"].as_array().unwrap();
    assert_eq!(answers.len(), 4);
    assert!(answers.windows(2).all(|pair| {
        pair[0]["answered_at"].as_i64().unwrap() > pair[1]["answered_at"].as_i64().unwrap()
    }));

    // Pagination on the wall.
    let (status, _, bytes) = call(app, Method::GET, "/api/wall?limit=2", None, None, &[]).await;
    assert_eq!(status, StatusCode::OK);
    let page1 = parse(&bytes);
    assert_eq!(page1["items"].as_array().unwrap().len(), 2);
    let cursor = page1["next_cursor"].as_i64().expect("next cursor");
    let (status, _, bytes) = call(
        app,
        Method::GET,
        &format!("/api/wall?limit=2&before={cursor}"),
        None,
        None,
        &[],
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let page2 = parse(&bytes);
    assert_eq!(page2["items"].as_array().unwrap().len(), 2);
    assert!(page2["next_cursor"].is_null());

    // Demo cannot be signed into.
    let (status, _, _) = call(
        app,
        Method::POST,
        "/api/auth/login",
        Some(json!({"handle": "demo", "password": "demo"})),
        None,
        &[],
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    // Visitors can still ask the demo page; it is stored but never published.
    let (status, _, _) = call(
        app,
        Method::POST,
        "/api/profiles/demo/questions",
        Some(json!({"body": "Is this thing on?"})),
        None,
        &[("x-forwarded-for", "203.0.113.30")],
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);

    // Bad cursor.
    let (status, _, _) = call(app, Method::GET, "/api/wall?before=abc", None, None, &[]).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn rate_limits_asks_and_logins() {
    let t = test_app(false);
    let app = &t.app;

    for index in 0..5 {
        let (status, _, bytes) = call(
            app,
            Method::POST,
            "/api/profiles/demo/questions",
            Some(json!({"body": format!("Question number {index}")})),
            None,
            &[("x-forwarded-for", "203.0.113.50")],
        )
        .await;
        assert_eq!(status, StatusCode::CREATED, "ask {index}: {}", text(&bytes));
    }
    let (status, headers, bytes) = call(
        app,
        Method::POST,
        "/api/profiles/demo/questions",
        Some(json!({"body": "One too many"})),
        None,
        &[("x-forwarded-for", "203.0.113.50")],
    )
    .await;
    assert_eq!(status, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(parse(&bytes)["error"]["code"], "rate_limited");
    assert!(headers.get("retry-after").is_some());

    // A different connection still has its own budget.
    let (status, _, _) = call(
        app,
        Method::POST,
        "/api/profiles/demo/questions",
        Some(json!({"body": "From somewhere else"})),
        None,
        &[("x-forwarded-for", "203.0.113.51")],
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);

    // Repeated wrong logins from one address are throttled.
    let mut saw_limit = false;
    for attempt in 0..10 {
        let (status, _, bytes) = call(
            app,
            Method::POST,
            "/api/auth/login",
            Some(json!({"handle": "mira", "password": "definitely-wrong"})),
            None,
            &[("x-forwarded-for", "198.51.100.77")],
        )
        .await;
        if status == StatusCode::TOO_MANY_REQUESTS {
            assert_eq!(parse(&bytes)["error"]["code"], "rate_limited");
            saw_limit = true;
            break;
        }
        assert_eq!(status, StatusCode::UNAUTHORIZED, "attempt {attempt}");
    }
    assert!(saw_limit, "login rate limit should trigger");
}

#[tokio::test]
async fn web_pages_meta_headers_and_csrf() {
    let t = test_app(true);
    let app = &t.app;
    let _cookie = register(app, "escape", "Mira <b>\"x\"</b>", "password123").await;

    // Profile-specific OG tags escape hostile display names.
    let (status, headers, bytes) = call(app, Method::GET, "/u/escape", None, None, &[]).await;
    assert_eq!(status, StatusCode::OK);
    let html = text(&bytes);
    assert!(
        html.contains("<title>Mira &lt;b&gt;&quot;x&quot;&lt;/b&gt; (@escape) — TalkTalk</title>")
    );
    assert!(html.contains("content=\"http://127.0.0.1:3000/og.png\""));
    assert!(html.contains("rel=\"canonical\" href=\"http://127.0.0.1:3000/u/escape\""));
    assert!(!html.contains("<b>\"x\"</b>"));
    assert_eq!(headers.get("x-content-type-options").unwrap(), "nosniff");
    assert_eq!(headers.get("x-frame-options").unwrap(), "DENY");
    assert_eq!(headers.get("referrer-policy").unwrap(), "same-origin");
    assert!(headers.get("permissions-policy").is_some());
    assert!(headers.get("content-security-policy").is_some());

    // Unknown profile and unknown page return real 404s with the SPA shell.
    let (status, _, bytes) = call(app, Method::GET, "/u/nobody", None, None, &[]).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert!(text(&bytes).contains("Page not found — TalkTalk"));

    let (status, _, _) = call(app, Method::GET, "/definitely-not-a-page", None, None, &[]).await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    // Landing page default meta.
    let (status, _, bytes) = call(app, Method::GET, "/", None, None, &[]).await;
    assert_eq!(status, StatusCode::OK);
    let html = text(&bytes);
    assert!(html.contains("<title>TalkTalk — Get grilled. Stay anonymous.</title>"));
    assert!(html.contains("og:title"));

    // Static assets.
    let (status, headers, _) = call(app, Method::GET, "/assets/styles.css", None, None, &[]).await;
    assert_eq!(status, StatusCode::OK);
    assert!(headers
        .get("content-type")
        .unwrap()
        .to_str()
        .unwrap()
        .starts_with("text/css"));
    assert!(html.contains("/assets/styles.css?v="));
    let (status, headers, _) = call(
        app,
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
    let (status, _, _) = call(app, Method::GET, "/assets/nope.js", None, None, &[]).await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    // API 404 is JSON, health works, robots and sitemap are served.
    let (status, _, bytes) = call(app, Method::GET, "/api/nope", None, None, &[]).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(parse(&bytes)["error"]["code"], "not_found");

    let (status, _, bytes) = call(app, Method::GET, "/api/health", None, None, &[]).await;
    assert_eq!(status, StatusCode::OK);
    let health = parse(&bytes);
    assert_eq!(health["ok"], true);
    assert_eq!(health["db"], "ok");
    assert_eq!(health["version"], env!("CARGO_PKG_VERSION"));

    let (status, _, bytes) = call(app, Method::GET, "/robots.txt", None, None, &[]).await;
    assert_eq!(status, StatusCode::OK);
    assert!(text(&bytes).contains("Disallow: /inbox"));

    let (status, _, bytes) = call(app, Method::GET, "/sitemap.xml", None, None, &[]).await;
    assert_eq!(status, StatusCode::OK);
    let sitemap = text(&bytes);
    assert!(sitemap.contains("/u/escape"));
    assert!(sitemap.contains("/u/demo"));

    let (status, headers, _) = call(app, Method::GET, "/og.png", None, None, &[]).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(headers.get("content-type").unwrap(), "image/png");

    // Cross-site browser mutations are blocked; same-origin passes the guard.
    let (status, _, bytes) = call(
        app,
        Method::POST,
        "/api/auth/login",
        Some(json!({"handle": "escape", "password": "password123"})),
        None,
        &[
            ("host", "127.0.0.1:3000"),
            ("origin", "https://evil.example"),
        ],
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_eq!(parse(&bytes)["error"]["code"], "cross_site_request");

    let (status, _, _) = call(
        app,
        Method::POST,
        "/api/auth/login",
        Some(json!({"handle": "escape", "password": "password123"})),
        None,
        &[
            ("host", "127.0.0.1:3000"),
            ("origin", "http://127.0.0.1:3000"),
        ],
    )
    .await;
    assert_eq!(status, StatusCode::OK);

    let (status, _, _) = call(
        app,
        Method::POST,
        "/api/profiles/demo/questions",
        Some(json!({"body": "Cross site"})),
        None,
        &[("sec-fetch-site", "cross-site")],
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
}
