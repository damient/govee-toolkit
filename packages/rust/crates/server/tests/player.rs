//! `/api/player` in a build without the engine of Stage.

#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

mod support;

use axum::http::StatusCode;
use serde_json::json;
use support::{app, call, folder, import};

#[tokio::test]
async fn the_player_starts_empty_and_a_load_says_that_the_build_cannot_play() {
    let dir = folder("player-unavailable");
    let app = app(&dir);
    let (status, state) = call(&app, "GET", "/api/player", "").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        state,
        json!({ "state": "empty", "t": 0.0, "duration": null, "track": null, "scene": null,
            "room": null, "output": { "lights": true, "audio": true }, "faults": [] })
    );
    let id = import(&app, "Song").await;
    let body = json!({ "track": id, "scene": "caliente" }).to_string();
    let (status, answer) = call(&app, "POST", "/api/player/load", &body).await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE, "{answer}");
    for route in ["play", "pause", "stop"] {
        let (status, _) = call(&app, "POST", &format!("/api/player/{route}"), "").await;
        assert_eq!(status, StatusCode::CONFLICT, "{route}");
    }
    let (_, state) = call(&app, "PUT", "/api/player/output", r#"{"audio":false}"#).await;
    assert_eq!(state["output"], json!({ "lights": true, "audio": false }));
    std::fs::remove_dir_all(&dir).unwrap();
}
