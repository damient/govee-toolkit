//! `/api/library`.

#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

mod support;

use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use serde_json::{Value, json};
use support::{Part, app, call, folder, import, multipart, music, raw};

#[tokio::test]
async fn an_import_writes_the_track_its_music_and_its_scenes() {
    let dir = folder("library-import");
    let app = app(&dir);
    assert_eq!(import(&app, "Caliente (Live)").await, "caliente-live");
    assert_eq!(import(&app, "Caliente (Live)").await, "caliente-live-2");

    let (status, listed) = call(&app, "GET", "/api/library", "").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(listed["folder"], json!(dir.join("Govee Studio")));
    assert_eq!(listed["effects"], json!([]));
    assert_eq!(
        listed["tracks"][0],
        json!({ "id": "caliente-live", "title": "Caliente (Live)", "audio": "audio.mp3",
            "duration": 167.523, "error": null,
            "scenes": [{ "id": "caliente", "name": "Caliente", "room": "room-1", "mode": "stream",
                "favorite": false, "played": null, "error": null }] })
    );
    let track = dir.join("Govee Studio/tracks/caliente-live");
    assert!(track.join("scenes/caliente.json").is_file());

    let (status, read) = call(&app, "GET", "/api/library/tracks/caliente-live/music", "").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(read, serde_json::from_slice::<Value>(&music()).unwrap());
    std::fs::remove_dir_all(&dir).unwrap();
}

#[tokio::test]
async fn the_audio_answers_a_range() {
    let dir = folder("library-audio");
    let app = app(&dir);
    let id = import(&app, "").await;
    assert_eq!(id, "song");
    let request = Request::get(format!("/api/library/tracks/{id}/audio"))
        .header(header::RANGE, "bytes=0-3")
        .body(Body::empty())
        .unwrap();
    let (status, body) = raw(&app, request).await;
    assert_eq!(status, StatusCode::PARTIAL_CONTENT);
    assert_eq!(body, b"ID3-");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[tokio::test]
async fn an_import_that_is_not_valid_leaves_nothing() {
    let dir = folder("library-invalid");
    let app = app(&dir);
    let music = music();
    let cases: [&[Part<'_>]; 3] = [
        &[("music", Some("music.json"), &music)],
        &[
            ("audio", Some("a.exe"), b"x"),
            ("music", Some("m.json"), &music),
        ],
        &[
            ("audio", Some("a.mp3"), b"x"),
            ("music", Some("m.json"), b"{}"),
        ],
    ];
    for parts in cases {
        let (status, _) = raw(&app, multipart(parts)).await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
    }
    let tracks = dir.join("Govee Studio/tracks");
    assert_eq!(std::fs::read_dir(&tracks).unwrap().count(), 0);
    std::fs::remove_dir_all(&dir).unwrap();
}

/// A build without `audio` refuses the file: it cannot read the duration.
#[cfg(feature = "audio")]
#[tokio::test]
async fn an_audio_file_alone_is_a_track_with_no_music_data() {
    let dir = folder("library-audio-alone");
    let app = app(&dir);
    let audio = support::wav();
    let (status, body) = raw(&app, multipart(&[("audio", Some("Rain.wav"), &audio)])).await;
    assert_eq!(
        status,
        StatusCode::CREATED,
        "{}",
        String::from_utf8_lossy(&body)
    );
    let (_, listed) = call(&app, "GET", "/api/library", "").await;
    assert_eq!(listed["tracks"][0]["id"], "rain");
    assert!((listed["tracks"][0]["duration"].as_f64().unwrap() - 1.0).abs() < 1e-3);
    let (status, _) = call(&app, "GET", "/api/library/tracks/rain/music", "").await;
    assert_eq!(status, StatusCode::CONFLICT);
    let (status, _) = raw(&app, multipart(&[("audio", Some("a.mp3"), b"x")])).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[tokio::test]
async fn a_scene_is_created_copied_checked_and_moved_to_the_trash() {
    let dir = folder("library-scenes");
    let app = app(&dir);
    let id = import(&app, "Song").await;
    let base = format!("/api/library/tracks/{id}/scenes");

    let (status, made) = call(&app, "POST", &base, r#"{"name":"Calm","room":"room-2"}"#).await;
    assert_eq!(status, StatusCode::CREATED, "{made}");
    assert_eq!(made["id"], "calm");
    assert_eq!(made["scene"]["layers"], json!([]));
    let (status, copy) = call(&app, "POST", &base, r#"{"from":"caliente"}"#).await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(copy["id"], "caliente-2");
    assert_eq!(copy["scene"]["layers"][0]["effect"], "poc/flame");

    let mut scene = copy["scene"].clone();
    scene["offset_ms"] = json!(40);
    scene["favorite"] = json!(true);
    let uri = format!("{base}/caliente-2");
    let (status, _) = call(&app, "PUT", &uri, &scene.to_string()).await;
    assert_eq!(status, StatusCode::OK);
    let (_, read) = call(&app, "GET", &uri, "").await;
    assert_eq!(read["offset_ms"], 40.0);
    assert_eq!(read["favorite"], true);
    let (_, again) = call(&app, "POST", &base, r#"{"from":"caliente-2"}"#).await;
    assert_eq!(again["scene"].get("favorite"), None);

    scene["layers"][0]["effect"] = json!("flame");
    let (status, _) = call(&app, "PUT", &uri, &scene.to_string()).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let (status, _) = call(&app, "PUT", &format!("{base}/nope"), &read.to_string()).await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    let (status, _) = call(&app, "DELETE", &uri, "").await;
    assert_eq!(status, StatusCode::OK);
    assert!(dir.join("trash/caliente-2.json").is_file());
    let (status, _) = call(&app, "GET", &uri, "").await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[tokio::test]
async fn a_track_goes_to_the_trash_and_a_bad_id_finds_nothing() {
    let dir = folder("library-delete");
    let app = app(&dir);
    let id = import(&app, "Song").await;
    let (status, _) = call(&app, "DELETE", &format!("/api/library/tracks/{id}"), "").await;
    assert_eq!(status, StatusCode::OK);
    assert!(dir.join("trash/song/track.json").is_file());
    let (_, listed) = call(&app, "GET", "/api/library", "").await;
    assert_eq!(listed["tracks"], json!([]));
    for uri in [
        "/api/library/tracks/song/music",
        "/api/library/tracks/..%2Fx/music",
    ] {
        let (status, _) = call(&app, "GET", uri, "").await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{uri}");
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

#[tokio::test]
async fn a_scene_with_no_track_gives_its_duration() {
    let dir = folder("library-free-scenes");
    let app = app(&dir);
    let base = "/api/library/scenes";
    let (status, _) = call(&app, "POST", base, r#"{"name":"Glow","room":"room-1"}"#).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let body = r#"{"name":"Glow","room":"room-1","duration":0.5}"#;
    let (status, _) = call(&app, "POST", base, body).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    let body = r#"{"name":"Glow","room":"room-1","duration":90}"#;
    let (status, made) = call(&app, "POST", base, body).await;
    assert_eq!(status, StatusCode::CREATED, "{made}");
    assert_eq!(made["id"], "glow");
    assert!(dir.join("Govee Studio/scenes/glow.json").is_file());
    let (status, copy) = call(&app, "POST", base, r#"{"from":"glow","name":"Glow 2"}"#).await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(copy["scene"]["duration"], 90.0);

    let (_, listed) = call(&app, "GET", "/api/library", "").await;
    assert_eq!(
        listed["scenes"][0],
        json!({ "id": "glow", "name": "Glow", "room": "room-1", "mode": "stream",
            "favorite": false, "played": null, "duration": 90.0, "error": null })
    );
    assert_eq!(listed["scenes"].as_array().unwrap().len(), 2);

    let mut scene = made["scene"].clone();
    scene["duration"] = json!(30);
    let (status, _) = call(&app, "PUT", &format!("{base}/glow"), &scene.to_string()).await;
    assert_eq!(status, StatusCode::OK);
    let (_, read) = call(&app, "GET", &format!("{base}/glow"), "").await;
    assert_eq!(read["duration"], 30.0);
    scene.as_object_mut().unwrap().remove("duration");
    let (status, _) = call(&app, "PUT", &format!("{base}/glow"), &scene.to_string()).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    let (status, _) = call(&app, "DELETE", &format!("{base}/glow-2"), "").await;
    assert_eq!(status, StatusCode::OK);
    assert!(dir.join("trash/glow-2.json").is_file());
    let (status, _) = call(&app, "GET", &format!("{base}/glow-2"), "").await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[tokio::test]
async fn a_scene_of_a_track_gives_no_duration() {
    let dir = folder("library-track-duration");
    let app = app(&dir);
    let id = import(&app, "Song").await;
    let body = r#"{"name":"Calm","room":"room-2","duration":10}"#;
    let uri = format!("/api/library/tracks/{id}/scenes");
    let (status, _) = call(&app, "POST", &uri, body).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    std::fs::remove_dir_all(&dir).unwrap();
}
