//! The player over time: a repeat at the end of a track, the held frame of a
//! pause.

#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use std::time::Duration;

use axum::http::StatusCode;

use super::tests::{call, setup};

#[tokio::test]
async fn a_track_that_repeats_plays_again_at_its_end() {
    let (dir, app, log) = setup("repeat", 0.1);
    let load = r#"{"track":"song","repeat":true}"#;
    let (status, state) = call(&app, "POST", "/api/player/load", load).await;
    assert_eq!(status, StatusCode::OK, "{state}");
    assert_eq!(state["repeat"], true);
    call(&app, "POST", "/api/player/play", "").await;
    tokio::time::sleep(Duration::from_millis(400)).await;
    let (_, state) = call(&app, "GET", "/api/player", "").await;
    assert_eq!(state["state"], "playing");
    let plays = log
        .lock()
        .unwrap()
        .iter()
        .filter(|l| l.starts_with("play"))
        .count();
    assert!(plays >= 2, "{:?}", log.lock().unwrap());
    call(&app, "POST", "/api/player/stop", "").await;
    std::fs::remove_dir_all(&dir).unwrap();
}

#[tokio::test]
async fn a_scene_does_not_repeat() {
    let (dir, app, _) = setup("repeat-scene", 60.0);
    let load = r#"{"track":"song","scene":"calm","repeat":true}"#;
    let (status, _) = call(&app, "POST", "/api/player/load", load).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[tokio::test(start_paused = true)]
async fn a_pause_sends_the_held_frame_each_20_s_until_the_stop() {
    let (dir, app, log) = setup("keep", 60.0);
    call(
        &app,
        "POST",
        "/api/player/load",
        r#"{"track":"song","scene":"calm"}"#,
    )
    .await;
    call(&app, "POST", "/api/player/play", "").await;
    call(&app, "POST", "/api/player/pause", "").await;
    log.lock().unwrap().clear();
    tokio::time::sleep(Duration::from_secs(65)).await;
    assert_eq!(*log.lock().unwrap(), ["held frame"; 3]);
    call(&app, "POST", "/api/player/stop", "").await;
    tokio::time::sleep(Duration::from_secs(60)).await;
    assert_eq!(
        *log.lock().unwrap(),
        // One frame at the stop, for the preview, then nothing.
        [
            "held frame",
            "held frame",
            "held frame",
            "stop",
            "held frame"
        ]
    );
    std::fs::remove_dir_all(&dir).unwrap();
}
