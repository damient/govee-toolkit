//! The `cues` session, with the fakes of `session_tests.rs`.

#![allow(clippy::unwrap_used, clippy::needless_pass_by_value)]

use std::collections::BTreeMap;
use std::sync::Arc;

use govee_toolkit::DeviceId;
use serde_json::{Value, json};

use super::engine::{Audio, Engine, Load, Output};
use super::lights::plans;
use super::session_tests::{Log, engine};
use crate::stage::{Music, RoomLight, RoomPixels, Scene, Stage};

fn scene(cues: Value) -> Scene {
    serde_json::from_value(
        json!({ "version": 1, "name": "c", "room": "r", "mode": "cues",
        "duration": 10, "lights": { "BB": { "lead": 0.5 } }, "cues": cues }),
    )
    .unwrap()
}

fn cues(color: &str) -> Value {
    json!([
        { "id": "c1", "at": 0, "set": { "power": true, "color": color } },
        { "id": "c2", "at": 2, "only": ["BB"], "set": { "scene": "Aurora" } },
        { "id": "c3", "at": 4, "set": { "brightness": 50 } },
    ])
}

fn load() -> Load {
    let scene = scene(cues("#ff0000"));
    let stage: Stage = serde_json::from_value(json!({ "room": "r", "size": [4, 4, 3],
        "lights": [{ "device": "AA", "position": [1, 1, 1] },
                   { "device": "BB", "position": [2, 2, 1] }] }))
    .unwrap();
    let lights = ["AA", "BB"].map(|device| RoomLight {
        device: device.to_owned(),
        ..Default::default()
    });
    let room = RoomPixels::build(&stage, &lights);
    Load {
        audio: Audio {
            path: None,
            duration: 10.0,
            device: None,
        },
        music: Arc::new(Music::silent(10.0)),
        plans: plans(&scene, &room, &BTreeMap::new()),
        scene,
        room,
        modules: crate::stage::Modules::new(),
        // CC has no position: it takes its cues, and the preview leaves it out.
        devices: ["AA", "BB", "CC"].map(DeviceId::new).to_vec(),
        scenes: BTreeMap::new(),
        blackout: false,
        transition: std::time::Duration::ZERO,
    }
}

fn take(log: &Log) -> Vec<String> {
    std::mem::take(&mut *log.lock().unwrap())
}

#[tokio::test(start_paused = true)]
async fn play_applies_the_state_then_each_tick_sends_the_cues_that_the_clock_passed() {
    let (engine, t, log) = engine();
    let mut session = engine.load(load()).unwrap();
    session.play(Output::default());
    assert_eq!(session.frame().rgb, [255, 0, 0, 255, 0, 0]);
    tokio::time::advance(super::timeline::LEAD_IN).await;
    for at in [1.0, 1.6, 4.0] {
        *t.lock().unwrap() = at;
        session.frame();
    }
    assert_eq!(session.frame().rgb, [127, 0, 0, 48, 48, 48]);
    session.stop();
    assert_eq!(
        take(&log),
        [
            "commands 3",
            "audio true",
            "commands open",
            r##"send AA {"power":true,"color":"#ff0000"}"##,
            r##"send BB {"power":true,"color":"#ff0000"}"##,
            r##"send CC {"power":true,"color":"#ff0000"}"##,
            "clock play",
            r#"send BB {"scene":"Aurora"}"#,
            r#"send AA {"brightness":50}"#,
            r#"send BB {"brightness":50}"#,
            r#"send CC {"brightness":50}"#,
            r#"commands stop ["BB"]"#,
        ]
    );
}

#[tokio::test]
async fn a_seek_and_a_live_edit_send_the_state_at_the_new_time() {
    let (engine, _, log) = engine();
    let mut session = engine.load(load()).unwrap();
    session.play(Output::default());
    take(&log);
    session.seek(3.0);
    session.scene(scene(cues("#00ff00"))).unwrap();
    let stream = serde_json::from_value(json!({ "version": 1, "room": "r" })).unwrap();
    assert!(session.scene(stream).is_err());
    assert_eq!(
        take(&log),
        [
            r##"send AA {"power":true,"color":"#ff0000"}"##,
            r#"send BB {"power":true,"scene":"Aurora"}"#,
            r##"send CC {"power":true,"color":"#ff0000"}"##,
            // BB shows its scene at 3 s: the new color changes AA and CC.
            r##"send AA {"power":true,"color":"#00ff00"}"##,
            r##"send CC {"power":true,"color":"#00ff00"}"##,
        ]
    );
}

#[tokio::test]
async fn a_preview_without_lights_sends_no_command() {
    let (engine, t, log) = engine();
    let mut session = engine.load(load()).unwrap();
    session.play(Output {
        lights: false,
        audio: false,
    });
    *t.lock().unwrap() = 5.0;
    session.frame();
    session.stop();
    assert!(take(&log).iter().all(|line| !line.starts_with("send")));
}

#[tokio::test]
async fn a_light_that_a_user_holds_takes_no_cue_and_comes_back_at_the_state_of_now() {
    let (engine, _, log) = engine();
    let mut session = engine.load(load()).unwrap();
    session.play(Output::default());
    take(&log);
    let holds = super::engine::Holds::from([
        (DeviceId::new("AA"), super::engine::Hold::Out),
        (DeviceId::new("CC"), super::engine::Hold::Level),
    ]);
    session.hold(&holds, 50);
    session.seek(4.5);
    session.hold(&super::engine::Holds::new(), 100);
    session.stop();
    assert_eq!(
        take(&log),
        [
            // The level changed: each light that the scene drives takes its
            // state.
            r##"send BB {"power":true,"color":"#ff0000"}"##,
            r##"send CC {"power":true,"color":"#ff0000"}"##,
            r#"send BB {"power":true,"brightness":25,"scene":"Aurora"}"#,
            r##"send CC {"power":true,"color":"#ff0000"}"##,
            r##"send AA {"power":true,"brightness":50,"color":"#ff0000"}"##,
            r#"send BB {"power":true,"brightness":50,"scene":"Aurora"}"#,
            r##"send CC {"power":true,"brightness":50,"color":"#ff0000"}"##,
            r#"commands stop ["BB"]"#,
        ]
    );
}
