//! A light with a front, such as a flood light: its beam, from `facings` in
//! `stages.json`.

#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

#[path = "stage/common.rs"]
mod common;

use govee_toolkit_server::stage::{
    DeviceFacts, EffectHost, Engine, Modules, Placement, RoomLight, RoomPixels, Scene, Stage,
};

/// White where `x` is over 3 m, black elsewhere.
const FAR: &str = r#"
local far = { id = "far", name = "Far" }
function far.pixel(state, px)
  if px.x > 3 then return 1, 1, 1 end
  return 0, 0, 0
end
local lit = { id = "lit", name = "Lit" }
function lit.pixel(state, px)
  if px.level then return 0, 0, 0 end
  return 1, 1, 1
end
return { id = "beam", name = "Beam", version = "1.0.0", effects = { far, lit } }
"#;

/// Two floods at `x = 0.5`, on one cable.
fn stage(facings: Option<Vec<[f64; 3]>>, outdoor: bool) -> Stage {
    Stage {
        room: "room".to_owned(),
        size: [4.0, 4.0, 3.0],
        outdoor,
        lights: vec![Placement {
            device: "FLOOD".to_owned(),
            path: Some(vec![[0.5, 1.0, 1.0], [0.5, 2.0, 1.0]]),
            facings,
            ..Placement::default()
        }],
        ..Stage::default()
    }
}

fn room(stage: &Stage) -> RoomPixels {
    let light = RoomLight {
        device: "FLOOD".to_owned(),
        facts: DeviceFacts {
            native_pixels: Some(2),
            units: Some(2),
            ..DeviceFacts::default()
        },
    };
    RoomPixels::build(stage, &[light])
}

fn close(a: [f64; 3], b: [f64; 3]) -> bool {
    a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-9)
}

#[test]
fn a_beam_ends_on_the_wall_floor_or_ceiling_that_it_meets_first() {
    let room = room(&stage(Some(vec![[1.0, 0.0, 0.0], [0.0, 0.0, -1.0]]), false));
    let beams = &room.lights[0].beams;
    assert!(close(beams[0].unwrap(), [4.0, 1.0, 1.0]), "{beams:?}");
    assert!(close(beams[1].unwrap(), [0.5, 2.0, 0.0]), "{beams:?}");
}

#[test]
fn outdoors_only_the_ground_stops_a_beam() {
    let room = room(&stage(Some(vec![[1.0, 0.0, 1.0], [0.0, 0.0, -1.0]]), true));
    let beams = &room.lights[0].beams;
    let far = 4.0 / 2.0_f64.sqrt();
    assert!(
        close(beams[0].unwrap(), [0.5 + far, 1.0, 1.0 + far]),
        "{beams:?}"
    );
    assert!(close(beams[1].unwrap(), [0.5, 2.0, 0.0]), "{beams:?}");
}

#[test]
fn outdoors_a_level_beam_lights_nothing() {
    let room = room(&stage(Some(vec![[1.0, 0.0, 0.29], [0.0, 0.0, -1.0]]), true));
    assert_eq!(room.lights[0].beams[0], None);
}

#[test]
fn a_light_without_facings_has_no_beam() {
    assert_eq!(
        room(&stage(None, false)).lights[0].beams,
        Vec::<Option<[f64; 3]>>::new()
    );
}

fn render(effect: &str, stage: &Stage) -> Vec<u8> {
    let mut modules = Modules::new();
    modules.insert(EffectHost::default().load(FAR.as_bytes()).unwrap());
    let scene: Scene = serde_json::from_value(serde_json::json!({
        "version": 1, "name": "beam", "room": "room",
        "master": { "gain": 1, "gamma": 1, "attack": 0.001, "release": 0.001 },
        "layers": [{ "id": "a", "effect": effect, "from": 0, "to": 10 }]
    }))
    .unwrap();
    let mut engine = Engine::new(scene, &room(stage), common::music(), &modules);
    assert_eq!(engine.faults(), Vec::new());
    for k in 0..30 {
        engine.render(f64::from(k) * 0.05);
    }
    engine.render(1.5).rgb().to_vec()
}

#[test]
fn an_effect_on_any_part_of_the_beam_lights_the_light() {
    let rgb = render(
        "beam/far",
        &stage(Some(vec![[1.0, 0.0, 0.0], [-1.0, 0.0, 0.0]]), false),
    );
    assert_eq!(rgb, [255, 255, 255, 0, 0, 0]);
}

#[test]
fn an_effect_can_leave_a_level_beam_black() {
    let rgb = render(
        "beam/lit",
        &stage(Some(vec![[1.0, 0.0, 0.0], [0.0, 0.0, -1.0]]), true),
    );
    assert_eq!(rgb, [0, 0, 0, 255, 255, 255]);
}
