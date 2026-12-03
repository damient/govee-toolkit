//! A track alone under a scene with no track: `load` with `mix`, and `lift`.

#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use std::path::Path;
use std::time::Duration;

use axum::http::StatusCode;
use serde_json::{Value, json};

use super::tests::{Log, call, setup};

/// Writes the scene `glow`, with no track.
fn glow(dir: &Path) {
    let scenes = dir.join("Govee Studio/scenes");
    std::fs::create_dir_all(&scenes).unwrap();
    let scene = json!({ "version": 1, "name": "Glow", "room": "room-1",
        "duration": 30, "layers": [] });
    std::fs::write(scenes.join("glow.json"), scene.to_string()).unwrap();
}

fn count(log: &Log, what: &str) -> usize {
    log.lock()
        .unwrap()
        .iter()
        .filter(|l| l.starts_with(what))
        .count()
}

async fn load(app: &axum::Router, body: &str) -> Value {
    let (status, state) = call(app, "POST", "/api/player/load", body).await;
    assert_eq!(status, StatusCode::OK, "{state}");
    state
}

#[tokio::test]
async fn a_scene_with_no_track_goes_over_a_track_that_plays() {
    let (dir, app, log) = setup("over", 60.0);
    glow(&dir);
    load(&app, r#"{"track":"song"}"#).await;
    call(&app, "POST", "/api/player/play", "").await;
    let state = load(&app, r#"{"scene":"glow","mix":true}"#).await;
    assert_eq!(
        (&state["scene"], &state["under"]),
        (&json!("glow"), &json!("song"))
    );
    assert_eq!(count(&log, "stop"), 0, "{:?}", log.lock().unwrap());
    call(&app, "POST", "/api/player/play", "").await;
    assert_eq!(count(&log, "play"), 2, "{:?}", log.lock().unwrap());
    call(&app, "POST", "/api/player/pause", "").await;
    assert_eq!(count(&log, "pause"), 2);
    let (_, state) = call(&app, "POST", "/api/player/stop", "").await;
    assert_eq!(state["under"], Value::Null);
    assert_eq!(count(&log, "stop"), 2);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[tokio::test]
async fn a_track_goes_under_a_scene_with_no_track_and_lift_keeps_it() {
    let (dir, app, log) = setup("under", 60.0);
    glow(&dir);
    load(&app, r#"{"scene":"glow"}"#).await;
    call(&app, "POST", "/api/player/play", "").await;
    let state = load(&app, r#"{"track":"song","mix":true}"#).await;
    assert_eq!(
        (&state["scene"], &state["under"]),
        (&json!("glow"), &json!("song"))
    );
    assert_eq!(state["state"], "playing");
    assert_eq!(count(&log, "play"), 2, "{:?}", log.lock().unwrap());
    let (status, state) = call(&app, "POST", "/api/player/lift", "").await;
    assert_eq!(status, StatusCode::OK, "{state}");
    assert_eq!(
        (
            &state["state"],
            &state["track"],
            &state["scene"],
            &state["under"]
        ),
        (
            &json!("playing"),
            &json!("song"),
            &Value::Null,
            &Value::Null
        )
    );
    call(&app, "POST", "/api/player/stop", "").await;
    std::fs::remove_dir_all(&dir).unwrap();
}

#[tokio::test]
async fn the_track_takes_the_player_back_at_the_end_of_the_scene() {
    let (dir, app, _) = setup("end", 0.1);
    glow(&dir);
    // The fake track ends as fast as the scene: `repeat` keeps it on.
    load(&app, r#"{"track":"song","repeat":true}"#).await;
    call(&app, "POST", "/api/player/play", "").await;
    load(&app, r#"{"scene":"glow","mix":true}"#).await;
    call(&app, "POST", "/api/player/play", "").await;
    tokio::time::sleep(Duration::from_millis(400)).await;
    let (_, state) = call(&app, "GET", "/api/player", "").await;
    assert_eq!(
        (&state["state"], &state["track"], &state["scene"]),
        (&json!("playing"), &json!("song"), &Value::Null)
    );
    call(&app, "POST", "/api/player/stop", "").await;
    std::fs::remove_dir_all(&dir).unwrap();
}

#[tokio::test]
async fn mix_replaces_a_track_with_a_scene_that_has_a_track() {
    let (dir, app, log) = setup("mix-replace", 60.0);
    load(&app, r#"{"track":"song"}"#).await;
    call(&app, "POST", "/api/player/play", "").await;
    let state = load(&app, r#"{"track":"song","scene":"calm","mix":true}"#).await;
    assert_eq!(state["under"], Value::Null);
    assert_eq!(count(&log, "stop"), 1);
    std::fs::remove_dir_all(&dir).unwrap();
}
