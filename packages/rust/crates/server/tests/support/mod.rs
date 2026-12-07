//! What the tests of the work folder share. Each test binary uses a part.

#![allow(dead_code, clippy::unwrap_used)]

use std::path::{Path, PathBuf};

use axum::Router;
use axum::body::Body;
use axum::http::{Request, StatusCode};
use govee_toolkit_server::{Options, Storage, Web, router};
use http_body_util::BodyExt;
use serde_json::Value;
use tower::ServiceExt;

pub(crate) fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("govee-server-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// A folder with `config` as its `config.yaml`.
pub(crate) fn folder_with(name: &str, config: &str) -> PathBuf {
    let dir = folder(name);
    std::fs::write(dir.join("config.yaml"), config).unwrap();
    dir
}

pub(crate) fn app(dir: &Path) -> Router {
    router(&Options {
        web: Web::None,
        storage: Some(Storage::in_dir(dir)),
        ..Options::default()
    })
    .unwrap()
}

pub(crate) async fn raw(app: &Router, request: Request<Body>) -> (StatusCode, Vec<u8>) {
    let response = app.clone().oneshot(request).await.unwrap();
    let status = response.status();
    let body = response.into_body().collect().await.unwrap().to_bytes();
    (status, body.to_vec())
}

pub(crate) async fn call(app: &Router, method: &str, uri: &str, body: &str) -> (StatusCode, Value) {
    let request = Request::builder()
        .method(method)
        .uri(uri)
        .header("content-type", "application/json")
        .body(Body::from(body.to_owned()))
        .unwrap();
    let (status, body) = raw(app, request).await;
    (status, serde_json::from_slice(&body).unwrap_or(Value::Null))
}

/// A write that sets up a test: an answer other than `200 OK` fails it.
pub(crate) async fn put_ok(app: &Router, uri: &str, body: &str) {
    let (status, answer) = call(app, "PUT", uri, body).await;
    assert_eq!(status, StatusCode::OK, "{uri}: {answer}");
}

/// A part of a form: the name, the file name, the bytes.
pub(crate) type Part<'a> = (&'a str, Option<&'a str>, &'a [u8]);

/// A `multipart/form-data` body.
pub(crate) fn multipart(parts: &[Part<'_>]) -> Request<Body> {
    let mut body = Vec::new();
    for (name, file, bytes) in parts {
        body.extend_from_slice(b"--BOUNDARY\r\n");
        let file = file
            .map(|f| format!("; filename=\"{f}\""))
            .unwrap_or_default();
        body.extend_from_slice(
            format!("Content-Disposition: form-data; name=\"{name}\"{file}\r\n\r\n").as_bytes(),
        );
        body.extend_from_slice(bytes);
        body.extend_from_slice(b"\r\n");
    }
    body.extend_from_slice(b"--BOUNDARY--\r\n");
    Request::post("/api/library/tracks")
        .header("content-type", "multipart/form-data; boundary=BOUNDARY")
        .body(Body::from(body))
        .unwrap()
}

pub(crate) fn music() -> Vec<u8> {
    serde_json::json!({ "version": 1, "duration": 167.523, "fps": 50, "tempo": 120,
        "beats": [0.5, 1.0], "downbeats": [0.5], "series": { "rms": [0, 12] } })
    .to_string()
    .into_bytes()
}

pub(crate) fn scene(name: &str) -> Vec<u8> {
    serde_json::json!({ "version": 1, "name": name, "room": "room-1",
        "rows": [{ "id": "lamp", "label": "lamp" }],
        "layers": [{ "id": "l1", "row": "lamp", "effect": "poc/flame", "from": 1, "to": 5 }] })
    .to_string()
    .into_bytes()
}

/// Imports a track and answers its id.
pub(crate) async fn import(app: &Router, title: &str) -> String {
    let scene = scene("Caliente");
    let music = music();
    let request = multipart(&[
        ("title", None, title.as_bytes()),
        ("audio", Some("Song.MP3"), b"ID3-audio-bytes-0123456789"),
        ("music", Some("music.json"), &music),
        ("scene", Some("a.json"), &scene),
    ]);
    let (status, body) = raw(app, request).await;
    assert_eq!(
        status,
        StatusCode::CREATED,
        "{}",
        String::from_utf8_lossy(&body)
    );
    let body: Value = serde_json::from_slice(&body).unwrap();
    body["track"]["id"].as_str().unwrap().to_owned()
}

/// One second of silence: a WAV of 8000 frames, mono, 16 bits.
pub(crate) fn wav() -> Vec<u8> {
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
