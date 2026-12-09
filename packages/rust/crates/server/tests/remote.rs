//! `/api/remote`.

#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

mod support;

use axum::http::StatusCode;
use serde_json::json;

use self::support::{app, call};

const ID: &str = "st_abcdefghijklmnop2345";

fn key() -> String {
    format!("sk_{}", "c3".repeat(32))
}

#[tokio::test]
async fn the_key_stays_on_the_server() {
    let dir = support::folder("remote-key");
    let app = app(&dir);
    let (status, answer) = call(&app, "GET", "/api/remote", "").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(answer["status"], json!({ "state": "off" }));
    assert_eq!(answer["relay"], "wss://lv.gvetk.com/v1/studio");
    let body = json!({ "enabled": true, "studio_id": ID, "key": key() }).to_string();
    let (status, answer) = call(&app, "PUT", "/api/remote", &body).await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    assert_eq!(answer["key_saved"], true);
    assert_eq!(answer["key_end"], "c3c3");
    assert!(!answer.to_string().contains(&key()), "{answer}");
    let file = std::fs::read_to_string(dir.join("server.json")).unwrap();
    assert!(file.contains(&key()));
    let (_, settings) = call(&app, "GET", "/api/settings", "").await;
    assert!(!settings.to_string().contains(&key()), "{settings}");
    let (_, answer) = call(&app, "PUT", "/api/remote", r#"{ "key": null }"#).await;
    assert_eq!(answer["key_saved"], false);
    assert_eq!(answer["studio_id"], ID, "an absent field keeps its value");
}

#[tokio::test]
async fn a_key_of_another_shape_is_refused() {
    let app = app(&support::folder("remote-shape"));
    let (status, _) = call(&app, "PUT", "/api/remote", r#"{ "key": "secret" }"#).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let (status, _) = call(
        &app,
        "PUT",
        "/api/remote",
        r#"{ "relay": "ws://example.com" }"#,
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn the_server_gives_each_action_its_id() {
    let app = app(&support::folder("remote-actions"));
    let body = json!({ "run": { "kind": "brightness", "level": 60 }, "pause": 5 }).to_string();
    let (status, answer) = call(&app, "POST", "/api/remote/actions", &body).await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    let action = &answer["actions"][0];
    assert_eq!(action["single"], true);
    let id = action["id"].as_str().unwrap().to_owned();
    assert_eq!(id.len(), 36);
    let path = format!("/api/remote/actions/{id}/renew");
    let (_, answer) = call(&app, "POST", &path, "").await;
    let renewed = answer["actions"][0]["id"].as_str().unwrap().to_owned();
    assert_ne!(renewed, id);
    let (status, _) = call(&app, "DELETE", &format!("/api/remote/actions/{id}"), "").await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let wrong = json!({ "run": { "kind": "brightness", "level": 0 } }).to_string();
    let path = format!("/api/remote/actions/{renewed}");
    let (status, _) = call(&app, "PUT", &path, &wrong).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let (_, answer) = call(&app, "DELETE", &path, "").await;
    assert_eq!(answer["actions"], json!([]));
}
