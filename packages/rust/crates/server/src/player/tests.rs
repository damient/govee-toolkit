#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use std::net::SocketAddr;
use std::path::Path;
use std::sync::{Arc, Mutex};

use axum::Router;
use axum::body::Body;
use axum::http::{Request, StatusCode};
use futures_util::StreamExt;
use http_body_util::BodyExt;
use serde_json::{Value, json};
use tokio_tungstenite::tungstenite::Message;
use tower::ServiceExt;

use super::engine::{Audio, Engine, Fault, Frame, Load, Output, Refusal, Session};
use crate::stage::Scene;
use crate::{Options, Storage, Web};

pub(super) type Log = Arc<Mutex<Vec<String>>>;

pub(super) fn count(log: &Log, what: &str) -> usize {
    log.lock()
        .unwrap()
        .iter()
        .filter(|l| l.starts_with(what))
        .count()
}

#[derive(Debug, Default)]
struct Fake {
    log: Log,
    duration: f64,
}

#[derive(Debug)]
struct FakeSession {
    log: Log,
    duration: f64,
    t: f64,
    playing: bool,
    pixels: usize,
    faults: Vec<Fault>,
}

impl Engine for Fake {
    fn load(&self, load: Load) -> Result<Box<dyn Session>, Refusal> {
        self.log
            .lock()
            .unwrap()
            .push(format!("load {}", load.scene.name));
        Ok(self.session(load.room.len()))
    }

    fn listen(&self, _: Audio) -> Result<Box<dyn Session>, Refusal> {
        self.log.lock().unwrap().push("listen".to_owned());
        Ok(self.session(0))
    }
}

impl Fake {
    fn session(&self, pixels: usize) -> Box<dyn Session> {
        Box::new(FakeSession {
            log: Arc::clone(&self.log),
            duration: self.duration,
            t: 0.0,
            playing: false,
            pixels,
            faults: Vec::new(),
        })
    }
}

impl FakeSession {
    fn log(&self, what: &str) {
        self.log.lock().unwrap().push(what.to_owned());
    }
}

impl Session for FakeSession {
    fn play(&mut self, output: Output) {
        self.log(&format!("play lights={}", output.lights));
        self.playing = true;
        self.faults.push(Fault {
            light: Some("BB".to_owned()),
            effect: None,
            error: "no answer".to_owned(),
        });
    }

    fn pause(&mut self) {
        self.log("pause");
        self.playing = false;
    }

    fn stop(&mut self) {
        self.log("stop");
        self.playing = false;
        self.t = 0.0;
    }

    fn seek(&mut self, t: f64) {
        self.t = t;
    }

    fn position(&self) -> f64 {
        self.t
    }

    fn duration(&self) -> f64 {
        self.duration
    }

    fn ended(&self) -> bool {
        self.t >= self.duration
    }

    fn scene(&mut self, scene: Scene) -> Result<(), String> {
        self.log(&format!("scene {}", scene.layers.len()));
        Ok(())
    }

    fn output(&mut self, output: Output) {
        self.log(&format!("output lights={}", output.lights));
    }

    fn frame(&mut self) -> Frame {
        if self.playing {
            self.t = (self.t + 0.05).min(self.duration);
        } else {
            self.log("held frame");
        }
        Frame {
            t: self.t,
            rgb: vec![7; self.pixels * 3],
        }
    }

    fn faults(&mut self) -> Vec<Fault> {
        std::mem::take(&mut self.faults)
    }
}

pub(crate) fn setup(name: &str, duration: f64) -> (std::path::PathBuf, Router, Log) {
    let dir = std::env::temp_dir().join(format!("govee-player-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let track = dir.join("Govee Studio/tracks/song");
    std::fs::create_dir_all(track.join("scenes")).unwrap();
    let write = |path: &Path, value: Value| std::fs::write(path, value.to_string()).unwrap();
    write(
        &track.join("track.json"),
        json!({ "version": 1, "title": "Song",
        "audio": "audio.mp3", "duration": duration }),
    );
    write(
        &track.join("music.json"),
        json!({ "version": 1, "duration": duration, "fps": 50,
        "tempo": 120, "beats": [0.5], "downbeats": [0.5], "series": { "rms": [0, 1] } }),
    );
    write(
        &dir.join("stages.json"),
        json!({ "version": "0.1.0", "stages": [{
        "room": "room-1", "size": [4, 4, 3],
        "lights": [{ "device": "AA", "position": [1, 1, 1] }, { "device": "BB", "position": [2, 2, 1] }] }] }),
    );
    write(
        &track.join("scenes/calm.json"),
        json!({ "version": 1, "name": "Calm",
        "room": "room-1", "layers": [] }),
    );
    write(
        &dir.join("rooms.json"),
        json!({ "version": "0.1.0",
        "rooms": [{ "id": "room-1", "name": "A", "devices": ["AA", "BB"] }] }),
    );
    let log = Log::default();
    let engine = Arc::new(Fake {
        log: Arc::clone(&log),
        duration,
    });
    let options = Options {
        web: Web::None,
        storage: Some(Storage::in_dir(&dir)),
        ..Options::default()
    };
    let app = crate::routes(
        &options,
        None,
        move |_| engine as Arc<dyn Engine>,
        None,
        crate::Capture::system(),
    )
    .unwrap()
    .0;
    (dir, app, log)
}

pub(crate) async fn call(app: &Router, method: &str, uri: &str, body: &str) -> (StatusCode, Value) {
    let request = Request::builder()
        .method(method)
        .uri(uri)
        .header("content-type", "application/json")
        .body(Body::from(body.to_owned()))
        .unwrap();
    let response = app.clone().oneshot(request).await.unwrap();
    let status = response.status();
    let body = response.into_body().collect().await.unwrap().to_bytes();
    (status, serde_json::from_slice(&body).unwrap_or(Value::Null))
}

const LOAD: &str = r#"{"track":"song","scene":"calm"}"#;

#[tokio::test]
async fn the_player_loads_plays_pauses_seeks_and_stops() {
    let (dir, app, log) = setup("machine", 60.0);
    let (_, state) = call(&app, "GET", "/api/player", "").await;
    assert_eq!(state["state"], "empty");
    assert_eq!(state["track"], Value::Null);
    let (status, _) = call(&app, "POST", "/api/player/play", "").await;
    assert_eq!(status, StatusCode::CONFLICT);

    let (status, state) = call(&app, "POST", "/api/player/load", LOAD).await;
    assert_eq!(status, StatusCode::OK, "{state}");
    assert_eq!(
        state,
        json!({ "state": "stopped", "t": 0.0, "duration": 60.0, "track": "song",
            "scene": "calm", "room": "room-1", "repeat": false,
            "output": { "lights": true, "audio": true }, "faults": [], "under": null,
            "device": null })
    );
    let (_, state) = call(&app, "POST", "/api/player/play", "").await;
    assert_eq!(state["state"], "playing");
    assert_eq!(
        state["faults"][0],
        json!({ "light": "BB", "effect": null, "error": "no answer" })
    );
    let (_, state) = call(&app, "POST", "/api/player/pause", "").await;
    assert_eq!(state["state"], "paused");
    let (_, state) = call(&app, "POST", "/api/player/play", "").await;
    assert_eq!(state["faults"].as_array().unwrap().len(), 1, "{state}");
    call(&app, "POST", "/api/player/pause", "").await;

    let (_, state) = call(&app, "POST", "/api/player/seek", r#"{"t":12.5}"#).await;
    assert_eq!(state["t"], 12.5);
    let (status, _) = call(&app, "POST", "/api/player/seek", r#"{"t":61}"#).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    let scene = |room: &str| {
        json!({ "version": 1, "name": "Calm", "room": room,
        "layers": [{ "id": "l", "effect": "p/f" }] })
        .to_string()
    };
    let (status, _) = call(&app, "PUT", "/api/player/scene", &scene("room-2")).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let (status, _) = call(&app, "PUT", "/api/player/scene", &scene("room-1")).await;
    assert_eq!(status, StatusCode::OK);

    let (_, state) = call(&app, "PUT", "/api/player/output", r#"{"lights":false}"#).await;
    assert_eq!(state["output"], json!({ "lights": false, "audio": true }));
    let (_, state) = call(&app, "POST", "/api/player/stop", "").await;
    assert_eq!(
        (&state["state"], &state["t"]),
        (&json!("stopped"), &json!(0.0))
    );
    assert_eq!(
        *log.lock().unwrap(),
        [
            "load Calm",
            "play lights=true",
            "pause",
            "play lights=true",
            "pause",
            // A seek and a live edit during a pause send the frame at once.
            "held frame",
            "scene 1",
            "held frame",
            // The stop sends the preview the frame at 0.
            "stop",
            "held frame"
        ]
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

#[tokio::test]
async fn a_load_without_a_scene_plays_the_track_alone() {
    let (dir, app, log) = setup("alone", 60.0);
    let (status, state) = call(&app, "POST", "/api/player/load", r#"{"track":"song"}"#).await;
    assert_eq!(status, StatusCode::OK, "{state}");
    assert_eq!(
        (&state["track"], &state["scene"], &state["room"]),
        (&json!("song"), &Value::Null, &Value::Null)
    );
    let (_, state) = call(&app, "POST", "/api/player/play", "").await;
    assert_eq!(state["state"], "playing");
    let scene = json!({ "version": 1, "name": "Calm", "room": "room-1", "layers": [] });
    let (status, _) = call(&app, "PUT", "/api/player/scene", &scene.to_string()).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let (status, _) = call(&app, "POST", "/api/player/load", r#"{"track":"nope"}"#).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(*log.lock().unwrap(), ["listen", "play lights=true"]);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[tokio::test]
async fn a_load_of_a_scene_that_is_not_there_answers_404() {
    let (dir, app, _) = setup("missing", 60.0);
    let (status, _) = call(
        &app,
        "POST",
        "/api/player/load",
        r#"{"track":"song","scene":"x"}"#,
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[tokio::test]
async fn the_preview_sends_the_state_then_frames_until_the_end() {
    let (dir, app, _) = setup("preview", 0.2);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let service = app
        .clone()
        .into_make_service_with_connect_info::<SocketAddr>();
    tokio::spawn(async move { axum::serve(listener, service).await });
    let url = format!("ws://{address}/api/player/ws");
    let (mut socket, _) = tokio_tungstenite::connect_async(url).await.unwrap();

    let text =
        |message: Message| -> Value { serde_json::from_str(message.to_text().unwrap()).unwrap() };
    assert_eq!(
        text(socket.next().await.unwrap().unwrap())["state"],
        "empty"
    );
    call(&app, "POST", "/api/player/load", LOAD).await;
    call(&app, "POST", "/api/player/play", "").await;

    let (mut frames, mut states) = (Vec::new(), Vec::new());
    while let Some(message) = socket.next().await {
        match message.unwrap() {
            Message::Binary(bytes) => frames.push(bytes),
            message => {
                let state = text(message);
                let done = state["state"] == "stopped" && !frames.is_empty();
                states.push(state);
                if done {
                    break;
                }
            }
        }
    }
    let frame = &frames[0];
    assert_eq!(&frame[0..4], b"GSF1");
    assert_eq!(u32::from_le_bytes(frame[12..16].try_into().unwrap()), 2);
    assert_eq!(frame.len(), 16 + 6);
    let t = |frame: &[u8]| f64::from_le_bytes(frame[4..12].try_into().unwrap());
    assert!(t(frames.last().unwrap()) > t(frame));
    let kinds: Vec<&Value> = states.iter().map(|state| &state["state"]).collect();
    assert_eq!(
        kinds,
        [&json!("stopped"), &json!("playing"), &json!("stopped")]
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_light_that_fails_again_keeps_one_fault_with_the_last_error() {
    let fault = |light: &str, effect: Option<&str>, error: &str| Fault {
        light: Some(light.to_owned()),
        effect: effect.map(str::to_owned),
        error: error.to_owned(),
    };
    let mut faults = Vec::new();
    assert!(super::merge(
        &mut faults,
        vec![
            fault("AA", None, "no answer"),
            fault("AA", None, "no answer")
        ]
    ));
    assert!(!super::merge(
        &mut faults,
        vec![fault("AA", None, "no answer")]
    ));
    assert!(super::merge(
        &mut faults,
        vec![
            fault("AA", None, "timed out"),
            fault("AA", Some("p/f"), "trap")
        ]
    ));
    assert_eq!(
        faults,
        [
            fault("AA", None, "timed out"),
            fault("AA", Some("p/f"), "trap")
        ]
    );
}
