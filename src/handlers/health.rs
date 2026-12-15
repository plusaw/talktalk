use axum::{extract::State, http::StatusCode, response::Response};
use serde_json::json;

use crate::{handlers::json_response, AppState};

pub async fn health(State(_state): State<AppState>) -> Response {
    json_response(
        StatusCode::OK,
        &json!({ "ok": true, "version": env!("CARGO_PKG_VERSION") }),
    )
}
