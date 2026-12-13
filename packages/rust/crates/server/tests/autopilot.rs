//! `/api/autopilot`, `autopilot.json`, the reset and the backup.

#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use std::path::{Path, PathBuf};

use axum::body::Body;
use axum::http::{Request, StatusCode};
use govee_toolkit_server::{Options, Storage, Web, router};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use tower::ServiceExt;

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "govee-server-autopilot-{name}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// A new router for each call: what it answers comes from the files.
async fn call(dir: &Path, method: &str, uri: &str, body: &Value) -> (StatusCode, Value) {
    let options = Options {
        web: Web::None,
        storage: Some(Storage::in_dir(dir)),
        ..Options::default()
    };
    let text = if body.is_null() {
        String::new()
    } else {
        body.to_string()
    };
    let request = Request::builder()
        .method(method)
        .uri(uri)
        .header("content-type", "application/json")
        .body(Body::from(text))
        .unwrap();
    let response = router(&options).unwrap().oneshot(request).await.unwrap();
    let status = response.status();
    let body = response.into_body().collect().await.unwrap().to_bytes();
    (status, serde_json::from_slice(&body).unwrap_or(Value::Null))
}

/// The `backup.json` of the zip of `GET /api/backup`.
async fn backup_document(dir: &Path) -> Value {
    let options = Options {
        web: Web::None,
        storage: Some(Storage::in_dir(dir)),
        ..Options::default()
    };
    let request = Request::get("/api/backup").body(Body::empty()).unwrap();
    let response = router(&options).unwrap().oneshot(request).await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let body = response.into_body().collect().await.unwrap().to_bytes();
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(body)).unwrap();
    serde_json::from_reader(zip.by_name("backup.json").unwrap()).unwrap()
}

fn program() -> Value {
    json!({
        "name": "Evening", "room": "room-1", "base": "scene-1", "transition_ms": 1000,
        "random": [{ "scene": { "kind": "basic", "scene": "scene-2" }, "min_s": 600, "max_s": 1200, "duration_s": 300, "weight": 2 }],
        "timed": [{ "scene": { "kind": "stage", "track": "rain", "scene": "storm" }, "at_s": 7200 }],
        "schedules": [{ "days": ["fri", "sat"], "start": "19:00", "end": "01:00" }],
    })
}

#[tokio::test]
async fn a_program_is_kept_and_starts_by_hand_with_the_switch_off() {
    let dir = folder("start");
    let (status, answer) = call(&dir, "GET", "/api/autopilot", &Value::Null).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(answer["enabled"], false);
    assert_eq!(answer["status"]["state"], "off");
    let (status, answer) = call(&dir, "POST", "/api/autopilot/programs", &program()).await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    assert_eq!(answer["programs"][0]["id"], "program-1");
    let start = json!({ "program": "program-1" });
    let (status, answer) = call(&dir, "POST", "/api/autopilot/start", &start).await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    let (_, answer) = call(&dir, "GET", "/api/autopilot", &Value::Null).await;
    assert_eq!(answer["active"][0]["program"], "program-1");
    assert_eq!(answer["active"][0]["manual"], true);
    let unknown = json!({ "program": "program-9" });
    let (status, _) = call(&dir, "POST", "/api/autopilot/start", &unknown).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (status, answer) = call(&dir, "POST", "/api/autopilot/stop", &Value::Null).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(answer["active"], json!([]));
    let base = json!({ "scene": null });
    let (status, _) = call(&dir, "POST", "/api/autopilot/play", &base).await;
    assert_eq!(status, StatusCode::CONFLICT, "no program runs");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[tokio::test]
async fn a_program_that_is_not_valid_is_refused() {
    let dir = folder("refused");
    let mut bad = program();
    bad["timed"][0]["duration_s"] = json!(60);
    let (status, _) = call(&dir, "POST", "/api/autopilot/programs", &bad).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[tokio::test]
async fn a_delete_of_the_program_that_runs_stops_it() {
    let dir = folder("delete");
    call(&dir, "PUT", "/api/autopilot", &json!({ "enabled": true })).await;
    call(&dir, "POST", "/api/autopilot/programs", &program()).await;
    let start = json!({ "program": "program-1" });
    call(&dir, "POST", "/api/autopilot/start", &start).await;
    let (status, answer) = call(
        &dir,
        "DELETE",
        "/api/autopilot/programs/program-1",
        &Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(answer["active"], json!([]));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[tokio::test]
async fn a_backup_carries_the_programs_and_a_reset_clears_them() {
    let dir = folder("backup");
    call(&dir, "POST", "/api/autopilot/programs", &program()).await;
    let backup = backup_document(&dir).await;
    assert_eq!(backup["autopilot"]["programs"][0]["name"], "Evening");
    let reset = json!({ "autopilot": true });
    let (status, answer) = call(&dir, "POST", "/api/reset", &reset).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(answer["autopilot"], true);
    let (_, answer) = call(&dir, "GET", "/api/autopilot", &Value::Null).await;
    assert_eq!(answer["programs"], json!([]));
    let (status, _) = call(&dir, "POST", "/api/backup", &backup).await;
    assert_eq!(status, StatusCode::OK);
    let (_, answer) = call(&dir, "GET", "/api/autopilot", &Value::Null).await;
    assert_eq!(answer["programs"][0]["name"], "Evening");
    std::fs::remove_dir_all(&dir).unwrap();
}
