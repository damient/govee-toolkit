//! The fixtures that the tests share: `tests/stage/data/`.

#![allow(dead_code, clippy::unwrap_used, clippy::expect_used)]

use std::sync::Arc;

use govee_toolkit_server::stage::{
    DeviceFacts, EffectHost, Engine, Modules, Music, Placement, RoomLight, RoomPixels, Scene, Stage,
};

pub(crate) const SCRIPT: &str = include_str!("data/effects.luau");
pub(crate) const MUSIC: &str = include_str!("data/music.json");
pub(crate) const SCENE: &str = include_str!("data/scene.json");

pub(crate) fn music() -> Arc<Music> {
    Arc::new(Music::new(serde_json::from_str(MUSIC).unwrap()).unwrap())
}

pub(crate) fn scene() -> Scene {
    serde_json::from_str(SCENE).unwrap()
}

pub(crate) fn modules() -> Modules {
    let mut m = Modules::new();
    m.insert(EffectHost::default().load(SCRIPT.as_bytes()).unwrap());
    m
}

/// `scene` on the fixtures.
pub(crate) fn engine_with(scene: Scene) -> Engine {
    Engine::new(scene, &room(), music(), &modules())
}

pub(crate) fn engine() -> Engine {
    engine_with(scene())
}

/// A strip of 3 pixels, then a bulb.
pub(crate) fn room() -> RoomPixels {
    let stage = Stage {
        room: "test-room".to_owned(),
        size: [4.0, 4.0, 3.0],
        objects: Vec::new(),
        lights: vec![
            Placement {
                device: "STRIP".to_owned(),
                path: Some(vec![[0.0, 0.0, 0.0], [3.0, 0.0, 0.0]]),
                ..Placement::default()
            },
            Placement {
                device: "BULB".to_owned(),
                position: Some([3.0, 0.0, 0.0]),
                ..Placement::default()
            },
        ],
    };
    let strip = DeviceFacts {
        native_pixels: Some(3),
        ..DeviceFacts::default()
    };
    let lights = [
        RoomLight {
            device: "STRIP".to_owned(),
            facts: strip,
        },
        RoomLight {
            device: "BULB".to_owned(),
            facts: DeviceFacts::default(),
        },
    ];
    RoomPixels::build(&stage, &lights)
}
