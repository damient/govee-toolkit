//! `/api/library/effects`.

#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

mod support;

use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use serde_json::{Value, json};
use support::{app, call, folder, raw};

/// A module with no code that carries its manifest in the custom section
/// that the server reads. Each length fits in one byte of LEB128.
fn module(id: &str) -> Vec<u8> {
    let manifest = json!({ "abi": 1, "id": id, "name": "POC", "version": "1.0.0",
        "effects": [{ "id": "flame", "name": "Flame", "kinds": ["lamp"],
            "params": [{ "key": "by", "type": "band", "default": "bass" }] }] })
    .to_string();
    let name = b"govee-stage-manifest";
    let mut payload = vec![u8::try_from(name.len()).unwrap()];
    payload.extend_from_slice(name);
    payload.extend_from_slice(manifest.as_bytes());
    let mut wasm = b"\0asm\x01\0\0\0\0".to_vec();
    let size = payload.len();
    wasm.extend([
        u8::try_from(size & 0x7f).unwrap() | 0x80,
        u8::try_from(size >> 7).unwrap(),
    ]);
    wasm.extend(payload);
    wasm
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
    let (status, body) = raw(&app, post("/api/library/effects", module("poc"))).await;
    assert_eq!(
        status,
        StatusCode::CREATED,
        "{}",
        String::from_utf8_lossy(&body)
    );
    let made: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(made["id"], "poc");

    let (_, listed) = call(&app, "GET", "/api/library", "").await;
    assert_eq!(listed["effects"][0]["id"], "poc");
    assert_eq!(
        listed["effects"][0]["manifest"]["effects"][0]["id"],
        "flame"
    );
    assert_eq!(listed["effects"][0]["error"], Value::Null);

    let (status, _) = raw(&app, post("/api/library/effects", module("poc"))).await;
    assert_eq!(status, StatusCode::CONFLICT);
    let (status, _) = raw(
        &app,
        post("/api/library/effects?replace=true", module("poc")),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);

    let request = Request::get("/api/library/effects/poc")
        .body(Body::empty())
        .unwrap();
    let response = tower::ServiceExt::oneshot(app.clone(), request)
        .await
        .unwrap();
    assert_eq!(response.headers()[header::CONTENT_TYPE], "application/wasm");
    let (_, bytes) = raw(
        &app,
        Request::get("/api/library/effects/poc")
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(bytes, module("poc"));

    let (status, _) = call(&app, "DELETE", "/api/library/effects/poc", "").await;
    assert_eq!(status, StatusCode::OK);
    assert!(dir.join("trash/poc.wasm").is_file());
    let (status, _) = call(&app, "DELETE", "/api/library/effects/poc", "").await;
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
        module("Bad Id"),
    ] {
        let (status, _) = raw(&app, post("/api/library/effects", body)).await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
    }
    assert!(!dir.join("Govee Studio/effects").exists());
    std::fs::remove_dir_all(&dir).unwrap();
}
