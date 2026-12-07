//! `/api/wifi`, and the `wifi` part of `POST /api/reset`.

#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

mod support;

use std::path::PathBuf;

use axum::Router;
use axum::http::StatusCode;
use serde_json::json;

use self::support::{app, call};

fn folder(name: &str) -> (PathBuf, Router) {
    let dir = support::folder_with(&format!("wifi-{name}"), "devices: {}\n");
    let app = app(&dir);
    (dir, app)
}

async fn save(app: &Router) {
    let body = json!({ "network": "Home", "password": "hunter22" }).to_string();
    let (status, answer) = call(app, "PUT", "/api/wifi", &body).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(answer, json!({ "network": "Home", "saved": true }));
}

#[tokio::test]
async fn nothing_is_saved_at_first() {
    let (_, app) = folder("empty");
    let (status, answer) = call(&app, "GET", "/api/wifi", "").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(answer, json!({ "network": null, "saved": false }));
}

#[tokio::test]
async fn the_password_stays_on_the_server() {
    let (dir, app) = folder("saved");
    save(&app).await;
    let (_, answer) = call(&app, "GET", "/api/wifi", "").await;
    assert_eq!(answer, json!({ "network": "Home", "saved": true }));
    let (_, settings) = call(&app, "GET", "/api/settings", "").await;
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
    let (_, app) = folder("delete");
    save(&app).await;
    let (status, answer) = call(&app, "DELETE", "/api/wifi", "").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(answer, json!({ "network": null, "saved": false }));
}

#[tokio::test]
async fn a_name_that_the_light_cannot_take_is_refused() {
    let (_, app) = folder("long");
    let long = "n".repeat(33);
    let body = json!({ "network": long, "password": "x" }).to_string();
    let (status, _) = call(&app, "PUT", "/api/wifi", &body).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let (_, answer) = call(&app, "GET", "/api/wifi", "").await;
    assert_eq!(answer["saved"], json!(false));
}

#[tokio::test]
async fn a_reset_of_the_wifi_keeps_the_prefs() {
    let (_, app) = folder("reset");
    save(&app).await;
    let (status, _) = call(&app, "PUT", "/api/settings", r#"{"theme":"light"}"#).await;
    assert_eq!(status, StatusCode::OK);
    let (status, answer) = call(&app, "POST", "/api/reset", r#"{"wifi":true}"#).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(answer["wifi"], json!(true));
    let (_, wifi) = call(&app, "GET", "/api/wifi", "").await;
    assert_eq!(wifi["saved"], json!(false));
    let (_, settings) = call(&app, "GET", "/api/settings", "").await;
    assert_eq!(settings["theme"], json!("light"));
}
