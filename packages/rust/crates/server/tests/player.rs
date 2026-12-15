//! A test never plays: play opens the audio output and the lights.

#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

mod support;

use axum::http::StatusCode;
use serde_json::json;
use support::{app, call, folder, multipart, music, put_ok, raw, wav};

#[tokio::test]
async fn a_scene_loads_seeks_and_stops_without_playing() {
    let dir = folder("player-load");
    let app = app(&dir);
    let (_, state) = call(&app, "GET", "/api/player", "").await;
    assert_eq!(
        state,
        json!({ "state": "empty", "t": 0.0, "duration": null, "track": null, "scene": null,
            "room": null, "repeat": false, "output": { "lights": true, "audio": true },
            "faults": [], "under": null, "device": null })
    );

    let rooms = json!({ "rooms": [{ "name": "Living", "devices": ["AA:BB"] }] });
    put_ok(&app, "/api/rooms", &rooms.to_string()).await;
    let scene = json!({ "version": 1, "name": "Calm", "room": "room-1", "layers": [] });
    let (music, scene, audio) = (music(), scene.to_string(), wav());
    let request = multipart(&[
        ("title", None, b"Song"),
        ("audio", Some("song.wav"), &audio),
        ("music", Some("music.json"), &music),
        ("scene", Some("calm.json"), scene.as_bytes()),
    ]);
    assert_eq!(raw(&app, request).await.0, StatusCode::CREATED);

    let load = r#"{"track":"song","scene":"calm"}"#;
    let (status, answer) = call(&app, "POST", "/api/player/load", load).await;
    assert_eq!(status, StatusCode::CONFLICT, "{answer}");

    let layout =
        json!({ "size": [4, 4, 3], "lights": [{ "device": "AA:BB", "position": [1, 1, 1] }] });
    put_ok(&app, "/api/stages/room-1", &layout.to_string()).await;
    let (status, state) = call(&app, "POST", "/api/player/load", load).await;
    assert_eq!(status, StatusCode::OK, "{state}");
    assert_eq!(state["state"], "stopped");
    // The decoded audio, or `duration` of `track.json` with no audio output.
    let duration = state["duration"].as_f64().unwrap();
    assert!(duration >= 1.0, "{state}");

    let (_, state) = call(&app, "POST", "/api/player/seek", r#"{"t":0.5}"#).await;
    assert_eq!(state["t"], 0.5);
    let (status, _) = call(&app, "POST", "/api/player/seek", r#"{"t":1000}"#).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let (_, state) = call(&app, "POST", "/api/player/stop", "").await;
    assert_eq!(
        (&state["state"], &state["t"]),
        (&json!("stopped"), &json!(0.0))
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

#[tokio::test]
async fn a_scene_with_no_track_loads_on_a_clock_of_its_duration() {
    let dir = folder("player-free");
    let app = app(&dir);
    let rooms = json!({ "rooms": [{ "name": "Living", "devices": ["AA:BB"] }] });
    put_ok(&app, "/api/rooms", &rooms.to_string()).await;
    let layout =
        json!({ "size": [4, 4, 3], "lights": [{ "device": "AA:BB", "position": [1, 1, 1] }] });
    put_ok(&app, "/api/stages/room-1", &layout.to_string()).await;
    let scene = r#"{"name":"Glow","room":"room-1","duration":45}"#;
    let (status, _) = call(&app, "POST", "/api/library/scenes", scene).await;
    assert_eq!(status, StatusCode::CREATED);

    let (status, _) = call(&app, "POST", "/api/player/load", "{}").await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let (status, state) = call(&app, "POST", "/api/player/load", r#"{"scene":"glow"}"#).await;
    assert_eq!(status, StatusCode::OK, "{state}");
    assert_eq!(
        (
            &state["track"],
            &state["scene"],
            &state["room"],
            &state["duration"]
        ),
        (&json!(null), &json!("glow"), &json!("room-1"), &json!(45.0))
    );
    let (_, state) = call(&app, "POST", "/api/player/seek", r#"{"t":44}"#).await;
    assert_eq!(state["t"], 44.0);
    let (status, _) = call(&app, "POST", "/api/player/seek", r#"{"t":46}"#).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[tokio::test]
async fn a_command_with_nothing_loaded_answers_409() {
    let dir = folder("player-empty");
    let app = app(&dir);
    for route in ["play", "pause", "stop"] {
        let (status, _) = call(&app, "POST", &format!("/api/player/{route}"), "").await;
        assert_eq!(status, StatusCode::CONFLICT, "{route}");
    }
    let (_, state) = call(&app, "PUT", "/api/player/output", r#"{"audio":false}"#).await;
    assert_eq!(state["output"], json!({ "lights": true, "audio": false }));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[tokio::test]
async fn a_load_records_when_the_scene_played() {
    let dir = folder("player-played");
    let app = app(&dir);
    let rooms = json!({ "rooms": [{ "name": "Living", "devices": ["AA:BB"] }] });
    put_ok(&app, "/api/rooms", &rooms.to_string()).await;
    let layout =
        json!({ "size": [4, 4, 3], "lights": [{ "device": "AA:BB", "position": [1, 1, 1] }] });
    put_ok(&app, "/api/stages/room-1", &layout.to_string()).await;
    for name in ["Glow", "Dusk"] {
        let scene = json!({ "name": name, "room": "room-1", "duration": 45 });
        let (status, _) = call(&app, "POST", "/api/library/scenes", &scene.to_string()).await;
        assert_eq!(status, StatusCode::CREATED);
    }

    let (status, _) = call(&app, "POST", "/api/player/load", r#"{"scene":"glow"}"#).await;
    assert_eq!(status, StatusCode::OK);
    let (_, library) = call(&app, "GET", "/api/library", "").await;
    let played = |id: &str| {
        library["scenes"]
            .as_array()
            .and_then(|all| all.iter().find(|s| s["id"] == id))
            .map(|s| s["played"].clone())
    };
    assert!(played("glow").is_some_and(|t| t.as_u64().is_some_and(|t| t > 0)));
    assert_eq!(played("dusk"), Some(json!(null)));
    let file = std::path::Path::new(library["folder"].as_str().unwrap()).join("played.json");
    assert!(std::fs::read_to_string(&file).unwrap().contains("\"glow\""));

    let (status, _) = call(&app, "DELETE", "/api/library/scenes/glow", "").await;
    assert_eq!(status, StatusCode::OK);
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(!text.contains("glow"), "{text}");
    std::fs::remove_dir_all(&dir).unwrap();
}
