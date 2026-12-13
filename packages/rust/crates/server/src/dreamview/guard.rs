//! The one check that keeps the lights for `DreamView`: a middleware on every
//! route of `/api`. Autopilot and remote access send through the same
//! router, so their requests meet it too.

use std::sync::Arc;

use axum::Json;
use axum::extract::{Request, State};
use axum::http::{Method, StatusCode};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use serde_json::json;

use super::DreamView;

/// The routes that send to a light, by method. `*` is one path segment.
const SENDS: &[(&Method, &str)] = &[
    (&Method::POST, "/apply"),
    (&Method::POST, "/devices/*/identify"),
    (&Method::POST, "/ble/*/identify"),
    (&Method::PUT, "/basic-scenes/active"),
    (&Method::POST, "/basic-scenes/*/play"),
    (&Method::POST, "/autopilot/start"),
    (&Method::POST, "/autopilot/play"),
    (&Method::POST, "/autopilot/release"),
    (&Method::PUT, "/autopilot/level"),
];

/// Under `/player`, every change sends to the lights or prepares a send,
/// except the stop.
fn player(method: &Method, path: &str) -> bool {
    (*method == Method::POST || *method == Method::PUT)
        && path.starts_with("/player/")
        && path != "/player/stop"
}

fn matches(pattern: &str, path: &str) -> bool {
    let mut parts = path.split('/');
    let mut wanted = pattern.split('/');
    loop {
        match (wanted.next(), parts.next()) {
            (None, None) => return true,
            (Some("*"), Some(part)) if !part.is_empty() => {}
            (Some(want), Some(part)) if want == part => {}
            _ => return false,
        }
    }
}

/// `path` without the `/api` prefix.
pub(crate) fn sends(method: &Method, path: &str) -> bool {
    player(method, path)
        || SENDS
            .iter()
            .any(|(m, pattern)| *m == method && matches(pattern, path))
}

pub(crate) async fn guard(
    State(dreamview): State<Arc<DreamView>>,
    request: Request,
    next: Next,
) -> Response {
    if dreamview.shared.owned() {
        let path = request.uri().path();
        let path = path.strip_prefix("/api").unwrap_or(path);
        if sends(request.method(), path) {
            let body = json!({ "error": "DreamView is on", "code": "dreamview" });
            return (StatusCode::CONFLICT, Json(body)).into_response();
        }
    }
    next.run(request).await
}
