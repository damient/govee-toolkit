//! `/api/library/effects`.

#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

mod support;

use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use serde_json::Value;
use support::{app, call, folder, raw};

/// The test module of `crates/stage`, as text: the host reads WAT too. Its
/// module id is `test`.
fn module() -> Vec<u8> {
    include_bytes!("../../stage/tests/data/effects.wat").to_vec()
}

fn post(uri: &str, body: Vec<u8>) -> Request<Body> {
    Request::post(uri)
        .header("content-type", "application/wasm")
        .body(Body::from(body))
        .unwrap()
}

#[tokio::test]
async fn a_module_is_imported_listed_exported_and_deleted() {
    let dir = folder("effects");
    let app = app(&dir);
    let (status, body) = raw(&app, post("/api/library/effects", module())).await;
    assert_eq!(
        status,
        StatusCode::CREATED,
        "{}",
        String::from_utf8_lossy(&body)
    );
    let made: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(made["id"], "test");

    let (_, listed) = call(&app, "GET", "/api/library", "").await;
    assert_eq!(listed["effects"][0]["id"], "test");
    assert_eq!(listed["effects"][0]["manifest"]["effects"][0]["id"], "warm");
    assert_eq!(listed["effects"][0]["error"], Value::Null);

    let (status, _) = raw(&app, post("/api/library/effects", module())).await;
    assert_eq!(status, StatusCode::CONFLICT);
    let (status, _) = raw(&app, post("/api/library/effects?replace=true", module())).await;
    assert_eq!(status, StatusCode::CREATED);

    let request = Request::get("/api/library/effects/test")
        .body(Body::empty())
        .unwrap();
    let response = tower::ServiceExt::oneshot(app.clone(), request)
        .await
        .unwrap();
    assert_eq!(response.headers()[header::CONTENT_TYPE], "application/wasm");
    let (_, bytes) = raw(
        &app,
        Request::get("/api/library/effects/test")
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(bytes, module());

    let (status, _) = call(&app, "DELETE", "/api/library/effects/test", "").await;
    assert_eq!(status, StatusCode::OK);
    assert!(dir.join("trash/test.wasm").is_file());
    let (status, _) = call(&app, "DELETE", "/api/library/effects/test", "").await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[tokio::test]
async fn a_file_without_a_manifest_is_refused() {
    let dir = folder("effects-invalid");
    let app = app(&dir);
    for body in [
        b"not wasm".to_vec(),
        b"\0asm\x01\0\0\0".to_vec(),
        b"(module)".to_vec(),
    ] {
        let (status, _) = raw(&app, post("/api/library/effects", body)).await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
    }
    assert!(!dir.join("Govee Studio/effects").exists());
    std::fs::remove_dir_all(&dir).unwrap();
}
