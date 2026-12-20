//! The session of `stage.rs`, with a clock and lights that record.

#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use govee_toolkit::DeviceId;
use serde_json::json;

use super::audio::Clock;
use super::commands::Commands;
use super::engine::{Audio, Engine, Fault, Load, Output};
use super::lights::{Entry, LightPlan, Lights, plans};
use super::stage::{Outputs, Stage as StageEngine};
pub(super) use super::tests::Log;
use crate::change::Set;
use crate::stage::{EffectHost, Modules, Music, Output as Rendered, RoomPixels, Scene, Stage};

#[derive(Debug)]
struct Hand {
    t: Arc<Mutex<f64>>,
    log: Log,
}

impl Clock for Hand {
    fn play(&mut self) -> Option<String> {
        self.log.lock().unwrap().push("clock play".to_owned());
        None
    }
    fn pause(&mut self) {}
    fn seek(&mut self, t: f64) {
        *self.t.lock().unwrap() = t;
    }
    fn position(&self) -> f64 {
        *self.t.lock().unwrap()
    }
    fn duration(&self) -> f64 {
        10.0
    }
    fn set_audio(&mut self, on: bool) {
        self.log.lock().unwrap().push(format!("audio {on}"));
    }
}

#[derive(Debug)]
struct Record {
    log: Log,
}

impl Lights for Record {
    fn open(&mut self) {
        self.log.lock().unwrap().push("lights open".to_owned());
    }
    fn frame(&mut self, t: f64, output: &Rendered, _: &Rendered, _: Option<u32>) {
        let lit = output.rgb().iter().any(|b| *b > 0);
        self.log
            .lock()
            .unwrap()
            .push(format!("lights frame {t:.1} {lit}"));
    }
    fn stop(&mut self) {
        self.log.lock().unwrap().push("lights stop".to_owned());
    }
    fn faults(&mut self) -> Vec<Fault> {
        vec![Fault {
            light: Some("BB".to_owned()),
            effect: None,
            error: "no answer".to_owned(),
        }]
    }
}

#[derive(Debug)]
struct Fakes {
    t: Arc<Mutex<f64>>,
    log: Log,
}

impl Outputs for Fakes {
    fn clock(&self, _: &Audio) -> Result<Box<dyn Clock>, String> {
        Ok(Box::new(Hand {
            t: Arc::clone(&self.t),
            log: Arc::clone(&self.log),
        }))
    }
    fn lights(
        &self,
        plans: Vec<LightPlan>,
        last_beat: Option<f64>,
        entry: Entry,
    ) -> Box<dyn Lights> {
        let blackout = entry.blackout;
        self.log.lock().unwrap().push(format!(
            "plans {} beats {} blackout {blackout}",
            plans.len(),
            last_beat.is_some()
        ));
        Box::new(Record {
            log: Arc::clone(&self.log),
        })
    }
    fn commands(&self, devices: Vec<DeviceId>) -> Box<dyn Commands> {
        self.log
            .lock()
            .unwrap()
            .push(format!("commands {}", devices.len()));
        Box::new(Record {
            log: Arc::clone(&self.log),
        })
    }
}

impl Commands for Record {
    fn open(&mut self) {
        self.log.lock().unwrap().push("commands open".to_owned());
    }
    fn send(&mut self, device: &str, set: Set) {
        let set = serde_json::to_string(&set).unwrap();
        self.log
            .lock()
            .unwrap()
            .push(format!("send {device} {set}"));
    }
    fn stop(&mut self, stored: &[String], _holds: &super::engine::Holds) {
        self.log
            .lock()
            .unwrap()
            .push(format!("commands stop {stored:?}"));
    }
    fn faults(&mut self) -> Vec<Fault> {
        Vec::new()
    }
}

fn load(offset_ms: f64) -> Load {
    let music = json!({ "version": 1, "duration": 10, "fps": 10, "tempo": 120,
        "beats": [1.0, 1.5], "downbeats": [1.0], "series": { "rms": vec![255; 100] } });
    let scene: Scene = serde_json::from_value(json!({ "version": 1, "name": "a", "room": "r",
        "offset_ms": offset_ms, "layers": [{ "id": "l", "row": "r", "effect": "none/flame" }] }))
    .unwrap();
    let stage: Stage = serde_json::from_value(json!({ "room": "r", "size": [4, 4, 3],
        "lights": [{ "device": "AA", "position": [1, 1, 1] }] }))
    .unwrap();
    let lights = [crate::stage::RoomLight {
        device: "AA".to_owned(),
        ..Default::default()
    }];
    let room = RoomPixels::build(&stage, &lights);
    let skus = [(DeviceId::new("AA"), "H6008".to_owned())].into();
    Load {
        audio: Audio {
            path: Some("audio.wav".into()),
            duration: 10.0,
            device: None,
        },
        music: Arc::new(Music::new(serde_json::from_value(music).unwrap()).unwrap()),
        plans: plans(&scene, &room, &skus),
        scene,
        room,
        modules: Modules::new(),
        devices: vec![DeviceId::new("AA")],
        scenes: BTreeMap::new(),
        blackout: true,
        transition: std::time::Duration::ZERO,
    }
}

pub(super) fn engine() -> (StageEngine, Arc<Mutex<f64>>, Log) {
    let (t, log) = (Arc::new(Mutex::new(0.0)), Log::default());
    let outputs = Arc::new(Fakes {
        t: Arc::clone(&t),
        log: Arc::clone(&log),
    });
    (StageEngine { outputs }, t, log)
}

#[tokio::test(start_paused = true)]
async fn the_lights_open_hold_black_for_the_lead_in_then_follow_the_clock() {
    let (engine, t, log) = engine();
    let mut session = engine.load(load(500.0)).unwrap();
    session.play(Output::default());
    let frame = session.frame();
    assert_eq!(frame.rgb, [0, 0, 0]);
    assert!(!log.lock().unwrap().contains(&"clock play".to_owned()));
    tokio::time::advance(super::timeline::LEAD_IN).await;
    *t.lock().unwrap() = 2.0;
    let frame = session.frame();
    assert!((frame.t - 2.0).abs() < 1e-9);
    session.stop();
    let log = log.lock().unwrap().clone();
    assert_eq!(
        log,
        [
            "plans 1 beats true blackout true",
            "audio true",
            "lights open",
            "clock play",
            // The frame at 2.0 s of audio renders 1.5 s of music.
            "lights frame 1.5 false",
            "lights stop",
        ]
    );
}

#[tokio::test(start_paused = true)]
async fn without_a_blackout_the_lead_in_sends_the_scene_to_the_lights() {
    let (engine, _, log) = engine();
    let mut load = load(0.0);
    load.blackout = false;
    let mut session = engine.load(load).unwrap();
    session.play(Output::default());
    session.frame();
    assert!(!log.lock().unwrap().contains(&"clock play".to_owned()));
    let log = log.lock().unwrap().clone();
    assert_eq!(
        log,
        [
            "plans 1 beats true blackout false",
            "audio true",
            "lights open",
            "lights frame 0.0 false",
        ]
    );
}

#[tokio::test]
async fn a_preview_without_lights_starts_at_once_and_reports_each_fault_once() {
    let (engine, _, log) = engine();
    let mut session = engine.load(load(0.0)).unwrap();
    let preview = Output {
        lights: false,
        audio: false,
    };
    session.play(preview);
    session.frame();
    let faults = session.faults();
    assert_eq!(faults.len(), 2, "{faults:?}");
    assert_eq!(faults[1].effect.as_deref(), Some("none/flame"));
    assert_eq!(session.faults().len(), 1);
    assert_eq!(
        *log.lock().unwrap(),
        [
            "plans 1 beats true blackout true",
            "audio false",
            "clock play"
        ]
    );
}

#[tokio::test]
async fn a_track_alone_plays_the_clock_and_opens_no_light() {
    let (engine, t, log) = engine();
    let audio = Audio {
        path: Some("audio.wav".into()),
        duration: 10.0,
        device: None,
    };
    let mut session = engine.listen(audio).unwrap();
    session.play(Output::default());
    *t.lock().unwrap() = 3.0;
    let frame = session.frame();
    assert_eq!(frame.rgb, [] as [u8; 0]);
    assert!((frame.t - 3.0).abs() < 1e-9);
    *t.lock().unwrap() = 10.0;
    assert!(session.ended());
    session.stop();
    assert_eq!(*log.lock().unwrap(), ["audio true", "clock play"]);
}

#[tokio::test]
async fn a_scene_with_no_track_plays_with_no_beat() {
    let (engine, t, log) = engine();
    let mut load = load(0.0);
    load.audio.path = None;
    load.music = Arc::new(Music::silent(10.0));
    let mut session = engine.load(load).unwrap();
    let preview = Output {
        lights: false,
        audio: false,
    };
    session.play(preview);
    *t.lock().unwrap() = 4.0;
    assert!((session.frame().t - 4.0).abs() < 1e-9);
    assert_eq!(
        *log.lock().unwrap(),
        [
            "plans 1 beats false blackout true",
            "audio false",
            "clock play"
        ]
    );
}

#[test]
fn a_light_takes_the_zones_and_the_rate_of_the_scene() {
    let load = load(0.0);
    let plan = &load.plans[0];
    assert_eq!(plan.device, DeviceId::new("AA"));
    assert_eq!(plan.zones, plan.pixels);
}

#[tokio::test]
async fn play_closes_the_lights_that_the_switch_turned_off_during_a_pause() {
    let (engine, _, log) = engine();
    let mut session = engine.load(load(0.0)).unwrap();
    session.play(Output::default());
    session.pause();
    let off = Output {
        lights: false,
        audio: true,
    };
    session.play(off);
    session.frame();
    let log = log.lock().unwrap().clone();
    assert_eq!(
        log.iter().filter(|l| *l == "lights stop").count(),
        1,
        "{log:?}"
    );
    assert!(
        !log.iter().any(|l| l.starts_with("lights frame")),
        "{log:?}"
    );
}

const WHITE: &str = r#"
local white = { id = "white", name = "White", params = {} }
function white.pixel() return 1, 1, 1 end
return { id = "white", name = "White", version = "1.0.0", effects = { white } }
"#;

#[tokio::test]
async fn the_frame_held_after_a_seek_shows_the_settled_colors() {
    let (engine, _, _) = engine();
    let mut load = load(0.0);
    load.scene = serde_json::from_value(json!({ "version": 1, "name": "a", "room": "r",
        "master": { "gain": 1, "gamma": 1.3, "attack": 0.5, "release": 0.5 },
        "layers": [{ "id": "l", "row": "r", "effect": "white/white" }] }))
    .unwrap();
    load.modules
        .insert(EffectHost::default().load(WHITE.as_bytes()).unwrap());
    let mut session = engine.load(load).unwrap();
    session.seek(5.0);
    let frame = session.frame();
    // One frame from black reaches about 18, the settle about 245.
    assert!(frame.rgb.iter().all(|b| *b > 230), "{:?}", frame.rgb);
}
