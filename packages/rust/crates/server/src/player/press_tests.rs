#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use axum::Router;
use axum::http::StatusCode;
use serde_json::{Value, json};

use super::tests::{call, count, setup};

const CALM: &str = r#"{"track":"song","scene":"calm"}"#;

async fn press(app: &Router, body: &str) -> (StatusCode, Value) {
    call(app, "POST", "/api/player/press", body).await
}

/// Adds the basic scene `scene-1` and marks it as active.
async fn mark(app: &Router) {
    let scene = json!({ "name": "Red", "lights": [{ "device": "AA" }] }).to_string();
    call(app, "POST", "/api/basic-scenes", &scene).await;
    let body = r#"{"id":"scene-1"}"#;
    let (status, list) = call(app, "PUT", "/api/basic-scenes/active", body).await;
    assert_eq!(status, StatusCode::OK, "{list}");
}

async fn active(app: &Router) -> Value {
    call(app, "GET", "/api/basic-scenes", "").await.1["active"].clone()
}

#[tokio::test]
async fn a_press_plays_a_scene_then_pauses_and_resumes_it() {
    let (dir, app, log) = setup("press", 60.0);
    for state in ["playing", "paused", "playing"] {
        let (status, player) = press(&app, CALM).await;
        assert_eq!(status, StatusCode::OK, "{player}");
        assert_eq!(player["state"], state);
        assert_eq!(
            (&player["track"], &player["scene"]),
            (&json!("song"), &json!("calm"))
        );
    }
    assert_eq!(count(&log, "load"), 1);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[tokio::test]
async fn a_press_over_a_basic_scene_loads_again_and_clears_its_mark() {
    let (dir, app, log) = setup("press-basic", 60.0);
    press(&app, CALM).await;
    mark(&app).await;
    let (_, player) = press(&app, CALM).await;
    assert_eq!(player["state"], "playing");
    assert_eq!(count(&log, "load"), 2);
    assert_eq!(active(&app).await, Value::Null);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[tokio::test]
async fn a_scene_that_does_not_load_keeps_the_mark_of_the_basic_scene() {
    let (dir, app, _) = setup("press-gone", 60.0);
    mark(&app).await;
    let (status, _) = press(&app, r#"{"track":"song","scene":"gone"}"#).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(active(&app).await, "scene-1");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[tokio::test]
async fn a_press_reaches_the_audio_output_of_the_room() {
    let (dir, app, _) = setup("press-output", 60.0);
    let room = json!({ "id": "room-1", "name": "A", "devices": ["AA", "BB"], "audio": "usb 1" });
    let rooms = json!({ "rooms": [room] }).to_string();
    let (status, answer) = call(&app, "PUT", "/api/rooms", &rooms).await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    for state in ["playing", "paused"] {
        let (_, player) = press(&app, CALM).await;
        assert_eq!(
            (&player["state"], &player["device"]),
            (&json!(state), &json!("usb 1"))
        );
    }
    std::fs::remove_dir_all(&dir).unwrap();
}
