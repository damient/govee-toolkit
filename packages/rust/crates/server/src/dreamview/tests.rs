#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::Router;
use axum::http::{Method, StatusCode};
use serde_json::{Value, json};

use super::guard::sends;
use super::preview::base64;
use super::rig::{Boxed, Light, LightState, Rig, Sink};
use super::source::{FaultKind, Sources};
use super::stub::Stub;
use super::{Capture, Shared, State};
use crate::events::Events;
use crate::player::tests::call;
use crate::{Options, Storage, Web};

type Log = Arc<Mutex<Vec<String>>>;

#[derive(Debug, Default)]
struct Fake {
    log: Log,
}

#[derive(Debug)]
struct FakeSink {
    device: String,
    log: Log,
}

fn light(device: &str, state: LightState) -> Light {
    Light {
        device: device.to_owned(),
        name: format!("Light {device}"),
        state,
        rate_hz: None,
        zones: Some(4),
        error: None,
    }
}

impl Rig for Fake {
    fn lights<'a>(&'a self, chosen: &'a [String]) -> Boxed<'a, Result<Vec<Light>, String>> {
        let all = vec![
            light("AA", LightState::Ok),
            light("BB", LightState::NoLan),
            light("CC", LightState::Ok),
        ];
        let lights = all
            .into_iter()
            .filter(|l| {
                let any = chosen.is_empty() && l.state == LightState::Ok;
                any || chosen.contains(&l.device)
            })
            .collect();
        Box::pin(async move { Ok(lights) })
    }

    fn open<'a>(&'a self, light: &'a Light, _hz: f64) -> Boxed<'a, Result<Box<dyn Sink>, String>> {
        let log = Arc::clone(&self.log);
        Box::pin(async move {
            if light.device == "CC" {
                return Err("no answer".to_owned());
            }
            log.lock().unwrap().push(format!("open {}", light.device));
            let sink: Box<dyn Sink> = Box::new(FakeSink {
                device: light.device.clone(),
                log,
            });
            Ok(sink)
        })
    }
}

impl Sink for FakeSink {
    fn zones(&self) -> usize {
        4
    }

    fn rate_hz(&self) -> f64 {
        10.0
    }

    fn send(&self, colors: &[[u8; 3]]) -> Result<(), String> {
        let line = format!("frame {} {}", self.device, colors.len());
        self.log.lock().unwrap().push(line);
        Ok(())
    }

    fn close(self: Box<Self>) -> Boxed<'static, ()> {
        Box::pin(async move {
            let line = format!("close {}", self.device);
            self.log.lock().unwrap().push(line);
        })
    }
}

fn count(log: &Log, what: &str) -> usize {
    log.lock()
        .unwrap()
        .iter()
        .filter(|l| l.starts_with(what))
        .count()
}

fn setup(name: &str, sources: Stub) -> (std::path::PathBuf, Router, Log) {
    let dir = std::env::temp_dir().join(format!("govee-dreamview-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let rooms = json!({ "version": "0.1.0", "rooms": [{ "id": "room-1", "name": "A", "devices": ["AA"] }] });
    std::fs::write(dir.join("rooms.json"), rooms.to_string()).unwrap();
    let options = Options {
        web: Web::None,
        storage: Some(Storage::in_dir(&dir)),
        ..Options::default()
    };
    let rig = Fake::default();
    let log = Arc::clone(&rig.log);
    let capture = Capture {
        sources: Arc::new(sources) as Arc<dyn Sources>,
        rig: Some(Arc::new(rig)),
    };
    let app = crate::routes(&options, None, crate::hardware, None, capture)
        .unwrap()
        .0;
    (dir, app, log)
}

async fn start(app: &Router, mode: &str) -> Value {
    let body = json!({ "mode": mode }).to_string();
    let (status, state) = call(app, "POST", "/api/dreamview/start", &body).await;
    assert_eq!(status, StatusCode::OK, "{state}");
    state
}

#[tokio::test]
async fn a_start_streams_to_each_light_and_a_stop_puts_them_back() {
    let (dir, app, log) = setup("run", Stub::default());
    let (_, off) = call(&app, "GET", "/api/dreamview", "").await;
    assert_eq!(off["state"], "off");
    assert_eq!(off["lights"].as_array().unwrap().len(), 2, "{off}");

    let on = start(&app, "screen").await;
    assert_eq!(on["state"], "on", "{on}");
    assert_eq!(on["mode"], "screen");
    assert_eq!(on["fault"], Value::Null);
    assert_eq!(on["lights"][0]["state"], "ok");
    assert_eq!(on["lights"][0]["rate_hz"], 10.0);
    assert_eq!(on["lights"][1]["state"], "unreachable");
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert!(count(&log, "frame AA 4") >= 2, "{:?}", log.lock().unwrap());
    assert_eq!(count(&log, "frame CC"), 0);

    let (status, off) = call(&app, "POST", "/api/dreamview/stop", "").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(off["state"], "off");
    assert_eq!(count(&log, "close AA"), 1);
    let frames = count(&log, "frame");
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert_eq!(count(&log, "frame"), frames, "no frame after the stop");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[tokio::test]
async fn the_music_mode_runs_an_effect_on_the_audio_and_a_new_start_replaces_the_run() {
    let (dir, app, log) = setup("music", Stub::default());
    start(&app, "screen").await;
    let on = start(&app, "music").await;
    assert_eq!(on["mode"], "music");
    assert_eq!(count(&log, "close AA"), 1, "the screen run closed first");
    tokio::time::sleep(Duration::from_millis(150)).await;
    assert!(count(&log, "frame AA 4") >= 2);
    let saved = std::fs::read_to_string(dir.join("dreamview.json")).unwrap();
    assert!(saved.contains("\"mode\": \"music\""), "{saved}");
    call(&app, "POST", "/api/dreamview/stop", "").await;
    std::fs::remove_dir_all(&dir).unwrap();
}

#[tokio::test]
async fn every_route_that_sends_to_a_light_answers_409_while_dreamview_is_on() {
    let (dir, app, _) = setup("guard", Stub::default());
    start(&app, "screen").await;
    let refused = [
        ("POST", "/api/apply", r#"{"devices":["AA"],"power":true}"#),
        ("POST", "/api/devices/AA/identify", ""),
        ("POST", "/api/player/play", ""),
        ("PUT", "/api/basic-scenes/active", "{}"),
        ("POST", "/api/autopilot/start", "{}"),
    ];
    for (method, uri, body) in refused {
        let (status, answer) = call(&app, method, uri, body).await;
        assert_eq!(status, StatusCode::CONFLICT, "{method} {uri}");
        assert_eq!(
            answer,
            json!({ "error": "DreamView is on", "code": "dreamview" })
        );
    }
    let (status, _) = call(&app, "GET", "/api/dreamview/settings", "").await;
    assert_eq!(status, StatusCode::OK);
    let (_, answer) = call(&app, "POST", "/api/player/stop", "").await;
    assert_ne!(answer["code"], "dreamview", "{answer}");

    call(&app, "POST", "/api/dreamview/stop", "").await;
    let (_, answer) = call(&app, "POST", "/api/player/play", "").await;
    assert_ne!(answer["code"], "dreamview", "{answer}");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn the_guard_names_the_routes_that_send() {
    assert!(sends(&Method::POST, "/apply"));
    assert!(sends(&Method::POST, "/devices/AA:BB/identify"));
    assert!(sends(&Method::PUT, "/player/holds"));
    assert!(sends(&Method::PUT, "/autopilot/level"));
    assert!(!sends(&Method::GET, "/devices/AA/status"));
    assert!(!sends(&Method::POST, "/devices//identify"));
    assert!(!sends(&Method::POST, "/player/stop"));
    assert!(!sends(&Method::POST, "/autopilot/stop"));
    assert!(!sends(&Method::PUT, "/dreamview/settings"));
}

#[tokio::test]
async fn a_capture_without_permission_fails_and_frees_the_lights() {
    let (dir, app, log) = setup("denied", Stub::refusing(FaultKind::Permission));
    let failed = start(&app, "screen").await;
    assert_eq!(failed["state"], "failed");
    assert_eq!(failed["fault"]["code"], "permission");
    assert_eq!(count(&log, "open"), 0);
    let (_, answer) = call(&app, "POST", "/api/player/play", "").await;
    assert_ne!(answer["code"], "dreamview", "{answer}");
    let (_, off) = call(&app, "POST", "/api/dreamview/stop", "").await;
    assert_eq!(off["state"], "off");
    assert_eq!(off["fault"], Value::Null);

    let (dir2, app, _) = setup("unsupported", Stub::refusing(FaultKind::Unsupported));
    let failed = start(&app, "music").await;
    assert_eq!(failed["fault"]["code"], "unsupported");
    std::fs::remove_dir_all(&dir).unwrap();
    std::fs::remove_dir_all(&dir2).unwrap();
}

#[tokio::test]
async fn a_start_with_no_light_that_opens_fails() {
    let (dir, app, _) = setup("none", Stub::default());
    let settings = crate::dreamview::Settings {
        lights: vec!["BB".to_owned(), "CC".to_owned()],
        ..crate::dreamview::Settings::default()
    };
    let body = serde_json::to_string(&settings).unwrap();
    let (status, _) = call(&app, "PUT", "/api/dreamview/settings", &body).await;
    assert_eq!(status, StatusCode::OK);
    let failed = start(&app, "screen").await;
    assert_eq!(failed["state"], "failed");
    assert_eq!(failed["fault"]["code"], "no_lights");
    assert_eq!(failed["lights"][0]["state"], "no_lan");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[tokio::test]
async fn the_settings_are_kept_and_a_bad_value_is_a_400_with_its_field() {
    let (dir, app, _) = setup("settings", Stub::default());
    let (_, settings) = call(&app, "GET", "/api/dreamview/settings", "").await;
    assert_eq!(settings["screen"]["smoothing"], 0.4);
    let mut changed = settings.clone();
    changed["screen"]["smoothing"] = json!(0.96);
    let (status, error) = call(&app, "PUT", "/api/dreamview/settings", &changed.to_string()).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(
        error["error"]
            .as_str()
            .unwrap()
            .contains("screen.smoothing"),
        "{error}"
    );
    changed["screen"]["smoothing"] = json!(0.9);
    let (status, saved) = call(&app, "PUT", "/api/dreamview/settings", &changed.to_string()).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(saved, changed);
    let text = std::fs::read_to_string(dir.join("dreamview.json")).unwrap();
    assert!(text.contains("\"smoothing\": 0.9"), "{text}");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[tokio::test]
async fn the_sources_and_the_permissions_come_from_the_capture() {
    let (dir, app, _) = setup("sources", Stub::default());
    let (_, sources) = call(&app, "GET", "/api/dreamview/sources", "").await;
    assert_eq!(sources["displays"][0]["primary"], true);
    assert_eq!(sources["outputs"][0]["id"], "out");
    assert_eq!(sources["inputs"], json!([]));
    assert_eq!(sources["faults"], json!({ "inputs": "no microphone" }));
    let (_, access) = call(&app, "GET", "/api/dreamview/permissions", "").await;
    assert_eq!(
        access,
        json!({ "screen": "granted", "microphone": "undetermined", "system_audio": "not_required" })
    );
    let body = r#"{"kind":"microphone"}"#;
    let (status, _) = call(&app, "POST", "/api/dreamview/permissions/request", body).await;
    assert_eq!(status, StatusCode::OK);
    let (status, _) = call(
        &app,
        "POST",
        "/api/dreamview/permissions/request",
        r#"{"kind":"camera"}"#,
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn each_change_of_state_publishes_one_dreamview_event() {
    let events = Events::new();
    let mut receiver = events.subscribe();
    let shared = Shared::new(events);
    shared.update(|status| status.state = State::Starting);
    shared.update(|status| status.state = State::Starting);
    let event: Value = serde_json::from_str(&receiver.try_recv().unwrap()).unwrap();
    assert_eq!(event["kind"], "dreamview");
    assert_eq!(event["state"], "starting");
    assert!(
        receiver.try_recv().is_err(),
        "an unchanged status sends nothing"
    );
}

#[test]
fn base64_pads_the_last_group() {
    assert_eq!(base64(b""), "");
    assert_eq!(base64(b"f"), "Zg==");
    assert_eq!(base64(b"ab"), "YWI=");
    assert_eq!(base64(b"foo"), "Zm9v");
    assert_eq!(base64(&[255, 0, 128, 1]), "/wCAAQ==");
}

#[tokio::test]
async fn a_room_keeps_its_lights_and_its_mapping_needs_a_layout() {
    let (dir, app, log) = setup("room", Stub::default());
    let mut settings = crate::dreamview::Settings {
        room: Some("room-1".to_owned()),
        ..Default::default()
    };
    settings.screen.mapping = super::settings::Mapping::Room;
    let body = serde_json::to_string(&settings).unwrap();
    call(&app, "PUT", "/api/dreamview/settings", &body).await;
    let (_, off) = call(&app, "GET", "/api/dreamview", "").await;
    assert_eq!(off["lights"].as_array().unwrap().len(), 1, "{off}");
    assert_eq!(off["lights"][0]["device"], "AA");
    // room-1 has no 3D layout: the lights open, then close.
    let failed = start(&app, "screen").await;
    assert_eq!(failed["fault"]["code"], "room", "{failed}");
    assert_eq!(count(&log, "close AA"), 1);
    // An unknown room fails before a light opens.
    settings.room = Some("nope".to_owned());
    let body = serde_json::to_string(&settings).unwrap();
    call(&app, "PUT", "/api/dreamview/settings", &body).await;
    let failed = start(&app, "music").await;
    assert_eq!(failed["fault"]["code"], "room", "{failed}");
    assert_eq!(count(&log, "close AA"), 1);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[tokio::test]
async fn the_status_lists_every_light_and_a_start_takes_the_chosen_ones() {
    let (dir, app, log) = setup("chosen", Stub::default());
    let (_, mut settings) = call(&app, "GET", "/api/dreamview/settings", "").await;
    settings["lights"] = json!(["AA", "BB"]);
    let (status, _) = call(
        &app,
        "PUT",
        "/api/dreamview/settings",
        &settings.to_string(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (_, off) = call(&app, "GET", "/api/dreamview", "").await;
    let listed: Vec<&str> = off["lights"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|light| light["device"].as_str())
        .collect();
    assert_eq!(listed, ["AA", "CC", "BB"], "{off}");
    let on = start(&app, "screen").await;
    assert_eq!(on["lights"].as_array().unwrap().len(), 2, "{on}");
    assert_eq!(count(&log, "open AA"), 1);
    assert_eq!(count(&log, "open CC"), 0);
    let _ = call(&app, "POST", "/api/dreamview/stop", "").await;
    std::fs::remove_dir_all(&dir).unwrap();
}
