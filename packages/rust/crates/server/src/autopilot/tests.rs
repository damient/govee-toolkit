#![allow(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::unused_async_trait_impl
)]

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use jiff::ZonedDateTime;
use jiff::civil::date;
use jiff::tz::TimeZone;
use serde_json::{Value, json};

use super::engine::{Autopilot, State};
use super::model::Scene;
use super::out::Out;
use super::tick::HOLD_S;
use super::{Clock, File, Random, Store};
use crate::events::Events;
use crate::rooms::{self, Rooms};
use crate::server;
use crate::signals::Awake;
use crate::store::Checked;

#[derive(Debug)]
struct Manual(Mutex<ZonedDateTime>);

impl Manual {
    fn add(&self, seconds: i64) {
        let mut now = self.0.lock().unwrap();
        let next = now.timestamp().as_second() + seconds;
        *now = jiff::Timestamp::from_second(next)
            .unwrap()
            .to_zoned_datetime(now.time_zone().clone());
    }
}

impl Clock for Manual {
    fn now(&self) -> ZonedDateTime {
        self.0.lock().unwrap().clone()
    }
}

#[derive(Debug)]
struct Fixed;

impl Random for Fixed {
    fn seed(&self) -> u64 {
        7
    }
}

/// Records what the engine sends.
#[derive(Debug, Default)]
struct Fake {
    sent: Mutex<Vec<String>>,
    offline: Mutex<Vec<String>>,
    playing: Mutex<bool>,
}

impl Fake {
    fn take(&self) -> Vec<String> {
        std::mem::take(&mut *self.sent.lock().unwrap())
    }

    fn log(&self, line: String) {
        self.sent.lock().unwrap().push(line);
    }
}

fn scene(id: &str, color: &str) -> Value {
    json!({ "id": id, "lights": [
        { "device": "AA:01", "on": true, "color": color },
        { "device": "AA:02", "on": true, "color": color },
        { "device": "BB:09", "on": true, "color": color },
    ] })
}

impl Out for Fake {
    async fn scene(&self, id: &str) -> Option<Value> {
        Some(scene(id, "#ff0000"))
    }

    async fn music(&self, scene: &Value) {
        self.log(format!("music {}", scene["id"].as_str().unwrap()));
    }

    async fn lights(&self, lights: Vec<(String, Value)>, transition_ms: u16) -> Vec<String> {
        let offline = self.offline.lock().unwrap().clone();
        let mut missed = Vec::new();
        for (device, _) in lights {
            self.log(format!("light {device} {transition_ms}"));
            if offline.contains(&device) {
                missed.push(device);
            }
        }
        missed
    }

    async fn stage(&self, scene: &Scene, offset: i64) -> bool {
        self.log(format!("stage {scene:?} {offset}"));
        *self.playing.lock().unwrap() = true;
        true
    }

    async fn player(&self) -> Value {
        let state = if *self.playing.lock().unwrap() {
            "playing"
        } else {
            "stopped"
        };
        json!({ "state": state })
    }

    async fn stop(&self) {
        self.log("stop".to_owned());
        *self.playing.lock().unwrap() = false;
    }

    async fn lengths(&self) -> Option<HashMap<Scene, u32>> {
        let storm = Scene::Stage {
            track: None,
            scene: "storm".to_owned(),
        };
        Some(HashMap::from([(storm, 90)]))
    }
}

struct Bench {
    autopilot: Autopilot,
    clock: Arc<Manual>,
    out: Fake,
    store: Arc<Store>,
    events: Events,
}

/// Thursday 2026-12-10, 12:00 in Paris. The room holds `AA:01` and
/// `AA:02`. A basic scene also names `BB:09`, which is in no room.
fn bench(program: &Value) -> Bench {
    let file = json!({ "version": "0.1.0", "programs": [program] });
    let store = Arc::new(Store::default());
    store
        .set(Some(File::parse(&file.to_string()).unwrap()), false)
        .unwrap();
    let server = Arc::new(server::Store::default());
    server
        .update(|server| server.settings.autopilot = true)
        .unwrap();
    let rooms = Arc::new(rooms::Store::default());
    let list = json!({ "version": "0.1.0", "rooms": [{ "id": "room-1", "name": "Living", "devices": ["AA:01", "AA:02"] }] });
    rooms
        .set(Some(Rooms::parse(&list.to_string()).unwrap()), false)
        .unwrap();
    let tz = TimeZone::get("Europe/Paris").unwrap();
    let now = date(2026, 12, 10)
        .at(12, 0, 0, 0)
        .to_zoned_datetime(tz)
        .unwrap();
    let clock = Arc::new(Manual(Mutex::new(now)));
    let events = Events::new();
    let autopilot = Autopilot::new(
        Arc::clone(&store),
        server,
        rooms,
        events.clone(),
        Arc::clone(&clock) as Arc<dyn Clock>,
        Arc::new(Fixed),
        Awake::default(),
    );
    Bench {
        autopilot,
        clock,
        out: Fake::default(),
        store,
        events,
    }
}

fn evening() -> Value {
    json!({
        "id": "program-1", "name": "Evening", "room": "room-1", "base": "base", "transition_ms": 800,
        "timed": [{ "scene": { "kind": "basic", "scene": "night" }, "at_s": 600, "duration_s": 60 }],
    })
}

#[tokio::test]
async fn a_program_shows_its_base_on_the_lights_of_its_room() {
    let b = bench(&evening());
    b.autopilot.tick(&b.out).await;
    assert_eq!(b.out.take(), Vec::<String>::new(), "no program runs");
    b.autopilot.start("program-1").await.unwrap();
    b.autopilot.tick(&b.out).await;
    assert_eq!(
        b.out.take(),
        ["music base", "light AA:01 800", "light AA:02 800"]
    );
    b.autopilot.tick(&b.out).await;
    assert_eq!(
        b.out.take(),
        Vec::<String>::new(),
        "the engine sends a change once"
    );
    b.clock.add(600);
    b.autopilot.tick(&b.out).await;
    assert_eq!(
        b.out.take(),
        ["music night", "light AA:01 800", "light AA:02 800"]
    );
    assert_eq!(b.autopilot.status().state, State::Running);
}

#[tokio::test]
async fn a_light_that_did_not_answer_gets_the_change_again() {
    let b = bench(&evening());
    b.out.offline.lock().unwrap().push("AA:02".to_owned());
    b.autopilot.start("program-1").await.unwrap();
    b.autopilot.tick(&b.out).await;
    b.out.take();
    assert_eq!(b.autopilot.status().waiting, ["AA:02"]);
    b.out.offline.lock().unwrap().clear();
    b.clock.add(10);
    b.autopilot.tick(&b.out).await;
    assert_eq!(b.out.take(), ["light AA:02 800"]);
    assert_eq!(b.autopilot.status().waiting, Vec::<String>::new());
}

#[tokio::test]
async fn a_change_by_a_user_stops_the_program_and_says_so() {
    let b = bench(&evening());
    let mut events = b.events.subscribe();
    b.autopilot.start("program-1").await.unwrap();
    b.autopilot.tick(&b.out).await;
    b.autopilot.touched(Some("tab-1"));
    b.autopilot.tick(&b.out).await;
    assert!(b.store.get().active.is_none());
    assert_eq!(b.autopilot.status().state, State::Idle);
    let mut stopped = None;
    while let Ok(text) = events.try_recv() {
        let event: Value = serde_json::from_str(&text).unwrap();
        if event["stopped"].is_string() {
            stopped = Some(event);
        }
    }
    let stopped = stopped.unwrap();
    assert_eq!(
        (stopped["stopped"].as_str(), stopped["by"].as_str()),
        (Some("manual"), Some("tab-1"))
    );
}

#[tokio::test]
async fn a_remote_action_holds_the_program_which_comes_back_to_its_base() {
    let b = bench(&evening());
    b.autopilot.start("program-1").await.unwrap();
    b.autopilot.tick(&b.out).await;
    b.out.take();
    b.autopilot.touched(Some(crate::remote::REMOTE));
    b.autopilot.tick(&b.out).await;
    assert_eq!(b.autopilot.status().state, State::Suspended);
    b.clock.add(HOLD_S - 1);
    b.autopilot.tick(&b.out).await;
    assert_eq!(b.out.take(), Vec::<String>::new());
    b.clock.add(1);
    b.autopilot.tick(&b.out).await;
    assert_eq!(
        b.out.take(),
        ["music base", "light AA:01 800", "light AA:02 800"]
    );
    assert_eq!(b.autopilot.status().state, State::Running);
}

#[tokio::test]
async fn a_schedule_starts_a_program_and_its_end_stops_it() {
    let mut program = evening();
    program["schedules"] = json!([{ "days": ["thu"], "start": "11:00", "end": "13:00" }]);
    let b = bench(&program);
    b.autopilot.tick(&b.out).await;
    let active = b.store.get().active.clone().unwrap();
    assert_eq!(active.program, "program-1");
    assert_eq!(b.clock.now().timestamp().as_second() - active.started, 3600);
    // An hour in, the timeline shows its base.
    assert_eq!(b.out.take()[0], "music base");
    b.clock.add(3600);
    b.autopilot.tick(&b.out).await;
    assert!(b.store.get().active.is_none());
    b.clock.add(60);
    b.autopilot.tick(&b.out).await;
    assert!(b.store.get().active.is_none(), "a schedule starts once");
}

#[tokio::test]
async fn a_restart_shows_the_state_of_now() {
    let b = bench(&evening());
    b.autopilot.start("program-1").await.unwrap();
    b.clock.add(610);
    let again = bench(&evening());
    again
        .store
        .set(Some(File::clone(&b.store.get())), false)
        .unwrap();
    again.clock.add(610);
    again.autopilot.tick(&again.out).await;
    assert_eq!(again.out.take()[0], "music night");
}

#[tokio::test]
async fn the_page_can_force_a_scene_of_the_program_and_keep_it() {
    let mut program = evening();
    program["random"] = json!([{ "scene": { "kind": "stage", "scene": "storm" }, "min_s": 3000, "max_s": 3000, "weight": 1 }]);
    let b = bench(&program);
    b.autopilot.start("program-1").await.unwrap();
    b.autopilot.tick(&b.out).await;
    b.out.take();
    let storm = Scene::Stage {
        track: None,
        scene: "storm".to_owned(),
    };
    b.autopilot.force(Some(storm.clone())).unwrap();
    b.autopilot.tick(&b.out).await;
    assert_eq!(b.out.take(), [format!("stage {storm:?} 0")]);
    assert!(b.autopilot.status().forced);
    let other = Scene::Basic {
        scene: "other".to_owned(),
    };
    assert!(b.autopilot.force(Some(other)).is_err());
    b.clock.add(90);
    b.autopilot.tick(&b.out).await;
    assert_eq!(
        b.out.take(),
        ["music base", "light AA:01 800", "light AA:02 800"]
    );
    assert!(b.store.get().active.is_some());
}

#[tokio::test]
async fn a_stop_from_the_page_stops_a_stage_scene_that_the_program_plays() {
    let mut program = evening();
    program["timed"] = json!([{ "scene": { "kind": "stage", "scene": "storm" }, "at_s": 0 }]);
    let b = bench(&program);
    b.autopilot.start("program-1").await.unwrap();
    b.autopilot.tick(&b.out).await;
    assert!(b.out.take()[0].starts_with("stage"));
    b.autopilot.stop().await.unwrap();
    b.autopilot.tick(&b.out).await;
    assert_eq!(b.out.take(), ["stop"]);
}

#[tokio::test]
async fn with_the_switch_off_only_a_start_by_hand_runs() {
    let b = bench(&evening());
    b.autopilot
        .server
        .update(|server| server.settings.autopilot = false)
        .unwrap();
    b.autopilot.tick(&b.out).await;
    assert_eq!(b.autopilot.status().state, State::Off);
    assert_eq!(b.out.take(), Vec::<String>::new());
    b.autopilot.start("program-1").await.unwrap();
    b.autopilot.tick(&b.out).await;
    assert_eq!(b.autopilot.status().state, State::Running);
    assert_eq!(b.out.take()[0], "music base");
}

#[tokio::test]
async fn a_change_of_a_light_of_the_room_stops_the_program_and_another_light_does_not() {
    let b = bench(&evening());
    b.autopilot.start("program-1").await.unwrap();
    b.autopilot.tick(&b.out).await;
    let applied = |client: &str, id: &str| {
        json!({ "v": 1, "kind": "applied", "client": client, "ids": [id], "power": true })
            .to_string()
    };
    b.autopilot.heard(&applied("tab-1", "BB:09"));
    b.autopilot.heard(&applied("autopilot", "AA:01"));
    b.autopilot.tick(&b.out).await;
    assert!(b.store.get().active.is_some());
    b.autopilot.heard(&applied("tab-1", "aa:02"));
    b.autopilot.tick(&b.out).await;
    assert!(b.store.get().active.is_none());
}
