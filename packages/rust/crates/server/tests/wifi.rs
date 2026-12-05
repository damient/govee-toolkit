//! `/api/wifi`, and the `wifi` part of `POST /api/reset`.

#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use std::path::{Path, PathBuf};

use axum::body::Body;
use axum::http::{Request, StatusCode};
use govee_toolkit_server::{Options, Storage, Web, router};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use tower::ServiceExt;

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("govee-server-wifi-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("config.yaml"), "devices: {}\n").unwrap();
    dir
}

async fn call(dir: &Path, method: &str, uri: &str, body: &str) -> (StatusCode, Value) {
    let options = Options {
        web: Web::None,
        storage: Some(Storage::in_dir(dir)),
        ..Options::default()
    };
    let request = Request::builder()
        .method(method)
        .uri(uri)
        .header("content-type", "application/json")
        .body(Body::from(body.to_owned()))
        .unwrap();
    let response = router(&options).unwrap().oneshot(request).await.unwrap();
    let status = response.status();
    let body = response.into_body().collect().await.unwrap().to_bytes();
    (status, serde_json::from_slice(&body).unwrap_or(Value::Null))
}

async fn save(dir: &Path) {
    let body = json!({ "network": "Home", "password": "hunter22" }).to_string();
    let (status, answer) = call(dir, "PUT", "/api/wifi", &body).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(answer, json!({ "network": "Home", "saved": true }));
}

#[tokio::test]
async fn nothing_is_saved_at_first() {
    let dir = folder("empty");
    let (status, answer) = call(&dir, "GET", "/api/wifi", "").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(answer, json!({ "network": null, "saved": false }));
}

#[tokio::test]
async fn the_password_stays_on_the_server() {
    let dir = folder("saved");
    save(&dir).await;
    let (_, answer) = call(&dir, "GET", "/api/wifi", "").await;
    assert_eq!(answer, json!({ "network": "Home", "saved": true }));
    let (_, settings) = call(&dir, "GET", "/api/settings", "").await;
    assert!(!settings.to_string().contains("hunter22"), "{settings}");
    let file = std::fs::read_to_string(dir.join("server.json")).unwrap();
    assert!(file.contains("hunter22"));
    let prefs = std::fs::read_to_string(dir.join("studio.json")).unwrap_or_default();
    assert!(!prefs.contains("hunter22"), "{prefs}");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(dir.join("server.json"))
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o077, 0, "{mode:o}");
    }
}

#[tokio::test]
async fn a_delete_forgets_the_network() {
    let dir = folder("delete");
    save(&dir).await;
    let (status, answer) = call(&dir, "DELETE", "/api/wifi", "").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(answer, json!({ "network": null, "saved": false }));
}

#[tokio::test]
async fn a_name_that_the_light_cannot_take_is_refused() {
    let dir = folder("long");
    let long = "n".repeat(33);
    let body = json!({ "network": long, "password": "x" }).to_string();
    let (status, _) = call(&dir, "PUT", "/api/wifi", &body).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let (_, answer) = call(&dir, "GET", "/api/wifi", "").await;
    assert_eq!(answer["saved"], json!(false));
}

#[tokio::test]
async fn a_reset_of_the_wifi_keeps_the_prefs() {
    let dir = folder("reset");
    save(&dir).await;
    let (status, _) = call(&dir, "PUT", "/api/settings", r#"{"theme":"light"}"#).await;
    assert_eq!(status, StatusCode::OK);
    let (status, answer) = call(&dir, "POST", "/api/reset", r#"{"wifi":true}"#).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(answer["wifi"], json!(true));
    let (_, wifi) = call(&dir, "GET", "/api/wifi", "").await;
    assert_eq!(wifi["saved"], json!(false));
    let (_, settings) = call(&dir, "GET", "/api/settings", "").await;
    assert_eq!(settings["theme"], json!("light"));
}
