//! `/api/player` with the engine of the server. A test loads and seeks, and
//! never plays: playing opens the audio output and the lights.

#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

mod support;

use axum::http::StatusCode;
use serde_json::json;
use support::{app, call, folder, multipart, music, raw};

/// One second of silence: a WAV of 8000 frames, mono, 16 bits.
fn wav() -> Vec<u8> {
    let data = vec![0_u8; 16000];
    let mut out = Vec::new();
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&u32::try_from(36 + data.len()).unwrap().to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    for word in [16_u32, 0x0001_0001, 8000, 16000, 0x0010_0002] {
        out.extend_from_slice(&word.to_le_bytes());
    }
    out.extend_from_slice(b"data");
    out.extend_from_slice(&u32::try_from(data.len()).unwrap().to_le_bytes());
    out.extend(data);
    out
}

#[tokio::test]
async fn a_scene_loads_seeks_and_stops_without_playing() {
    let dir = folder("player-load");
    let app = app(&dir);
    let (_, state) = call(&app, "GET", "/api/player", "").await;
    assert_eq!(
        state,
        json!({ "state": "empty", "t": 0.0, "duration": null, "track": null, "scene": null,
            "room": null, "output": { "lights": true, "audio": true }, "faults": [] })
    );

    let rooms = json!({ "rooms": [{ "name": "Living", "devices": ["AA:BB"] }] });
    call(&app, "PUT", "/api/rooms", &rooms.to_string()).await;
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
    call(&app, "PUT", "/api/stages/room-1", &layout.to_string()).await;
    let (status, state) = call(&app, "POST", "/api/player/load", load).await;
    assert_eq!(status, StatusCode::OK, "{state}");
    assert_eq!(state["state"], "stopped");
    // The decoded audio, or `duration` of `track.json` without the audio
    // output.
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
