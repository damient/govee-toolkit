//! What the tests of the work folder share. Each test binary uses a part.

#![allow(dead_code, clippy::unwrap_used)]

use std::path::{Path, PathBuf};

use axum::Router;
use axum::body::Body;
use axum::http::{Request, StatusCode};
use govee_toolkit_server::{Options, Storage, Web, router};
use http_body_util::BodyExt;
use serde_json::Value;
use tower::ServiceExt;

pub fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("govee-server-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

pub fn app(dir: &Path) -> Router {
    router(&Options {
        web: Web::None,
        storage: Some(Storage::in_dir(dir)),
        ..Options::default()
    })
    .unwrap()
}

pub async fn raw(app: &Router, request: Request<Body>) -> (StatusCode, Vec<u8>) {
    let response = app.clone().oneshot(request).await.unwrap();
    let status = response.status();
    let body = response.into_body().collect().await.unwrap().to_bytes();
    (status, body.to_vec())
}

pub async fn call(app: &Router, method: &str, uri: &str, body: &str) -> (StatusCode, Value) {
    let request = Request::builder()
        .method(method)
        .uri(uri)
        .header("content-type", "application/json")
        .body(Body::from(body.to_owned()))
        .unwrap();
    let (status, body) = raw(app, request).await;
    (status, serde_json::from_slice(&body).unwrap_or(Value::Null))
}
