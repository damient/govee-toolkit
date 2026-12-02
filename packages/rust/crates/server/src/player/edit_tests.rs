#![allow(clippy::unwrap_used)]

use axum::http::StatusCode;
use serde_json::json;

use super::tests::{call, setup};

#[tokio::test]
async fn a_write_of_the_scene_that_is_loaded_reaches_the_player() {
    let (dir, app, log) = setup("saved", 60.0);
    call(
        &app,
        "POST",
        "/api/player/load",
        r#"{"track":"song","scene":"calm"}"#,
    )
    .await;
    let scene = json!({ "version": 1, "name": "Calm", "room": "room-1",
        "layers": [{ "id": "l", "effect": "p/f" }, { "id": "m", "effect": "p/f" }] });
    let uri = "/api/library/tracks/song/scenes/calm";
    let (status, body) = call(&app, "PUT", uri, &scene.to_string()).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    call(&app, "POST", "/api/player/stop", "").await;
    let (status, _) = call(&app, "POST", "/api/player/load", r#"{"track":"song"}"#).await;
    assert_eq!(status, StatusCode::OK);
    call(&app, "PUT", uri, &scene.to_string()).await;
    assert_eq!(
        *log.lock().unwrap(),
        // The second write finds the track alone loaded: no "scene".
        [
            "load Calm",
            "scene 2",
            "held frame",
            "stop",
            "held frame",
            "listen",
            // A load stops the session before it.
            "stop"
        ]
    );
    std::fs::remove_dir_all(&dir).unwrap();
}
