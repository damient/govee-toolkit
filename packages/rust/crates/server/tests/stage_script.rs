//! The globals and the sandbox that a Luau effect script sees.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

#[path = "stage/common.rs"]
mod common;

use govee_toolkit_server::stage::{EffectHost, Engine, FaultKind, Layer, Modules, Scene};
use serde_json::json;

/// A module of one effect `t/e` with this body, then the frame at 1 s.
fn render(body: &str) -> (Vec<u8>, Vec<(FaultKind, String)>) {
    let script = format!(
        "local e = {{ id = 'e', name = 'E' }}\n{body}\n\
         return {{ id = 't', name = 'T', version = '1', effects = {{ e }} }}"
    );
    let mut modules = Modules::new();
    modules.insert(EffectHost::default().load(script.as_bytes()).unwrap());
    let layer: Layer =
        serde_json::from_value(json!({ "id": "l", "effect": "t/e", "fade": 0 })).unwrap();
    let mut scene = Scene {
        layers: vec![layer],
        ..common::scene()
    };
    scene.master.get_or_insert_default().attack = 0.0;
    scene.lights.clear();
    let mut engine = Engine::new(scene, &common::room(), common::music(), &modules);
    let rgb = engine.render(1.0).rgb().to_vec();
    let faults = engine
        .faults()
        .iter()
        .map(|f| (f.kind, f.message.clone()))
        .collect();
    (rgb, faults)
}

#[test]
fn the_sandbox_gives_no_file_no_clock_and_no_print() {
    let (rgb, faults) = render(
        "function e.pixel()\n\
           local closed = io == nil and os == nil and require == nil and print == nil\n\
           return closed and { 0, 1, 0 } or { 1, 0, 0 }\n\
         end",
    );
    assert_eq!(faults, []);
    assert_eq!(rgb[0], 0);
    assert!(rgb[1] > 0);
}

#[test]
fn a_pixel_sees_its_light_and_its_place() {
    let (rgb, faults) = render(
        "function e.pixel(state, px, f, ctx)\n\
           local light = ctx.lights[px.light]\n\
           if light.kind == px.kind and px.kind == 'strip' then return 0, 0, px.u end\n\
           return nil\n\
         end",
    );
    assert_eq!(faults, []);
    assert!(
        rgb[2] < rgb[5] && rgb[5] < rgb[8],
        "u grows along the strip"
    );
    assert_eq!(&rgb[9..], [0, 0, 0], "the bulb is left");
}

#[test]
fn the_helpers_answer_colors() {
    let (rgb, faults) = render(
        "function e.pixel(state, px, f)\n\
           local c = mix(hex('#ff0000'), hsv(0, 0, 0), 0)\n\
           local p = palette(0)\n\
           assert(#p == 3 and f.bands.bass ~= nil and f.beat.index ~= nil)\n\
           return scale(c, 1)\n\
         end",
    );
    assert_eq!(faults, []);
    assert!(rgb[0] > 0);
    assert_eq!(rgb[1], 0);
}

#[test]
fn origin_and_events_read_the_room_and_the_music_of_the_layer() {
    let (rgb, faults) = render(
        "function e.pixel(state, px, f, ctx)\n\
           local a, c = origin('cycle', 0), ctx.lights[1].center\n\
           local b = origin('BULB')\n\
           local ok = a.x == c[1] and a.y == c[2] and b.x == 3\n\
           ok = ok and #events({ { 0.5 }, { 2 } }, 0, 1) == 1 and thinner('beat')(1)\n\
           return ok and { 0, 1, 0 } or { 1, 0, 0 }\n\
         end",
    );
    assert_eq!(faults, []);
    assert_eq!(rgb[0], 0);
    assert!(rgb[1] > 0);
}

#[test]
fn a_script_that_takes_too_much_memory_stops() {
    let (_, faults) = render(
        "function e.create()\n\
           local t = {}\n\
           for i = 1, 1e8 do t[i] = i end\n\
           return t\n\
         end\n\
         function e.pixel() return nil end",
    );
    assert_eq!(faults.len(), 1);
    assert!(
        matches!(faults[0].0, FaultKind::Create | FaultKind::Budget),
        "{faults:?}"
    );
}

#[test]
fn a_wrong_answer_stops_the_layer() {
    let (_, faults) = render("function e.pixel() return 'red' end");
    assert_eq!(faults.len(), 1);
    assert_eq!(faults[0].0, FaultKind::Error);
    assert!(faults[0].1.contains("pixel must answer"), "{faults:?}");
}

#[test]
fn the_examples_of_the_docs_run() {
    let doc = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../../docs/stage.md"),
    )
    .unwrap();
    let examples = doc.split("### Examples").nth(1).unwrap();
    let examples = examples.split("\n## ").next().unwrap();
    let scripts: Vec<&str> = examples
        .split("```lua\n")
        .skip(1)
        .filter_map(|s| s.split("```").next())
        .collect();
    assert_eq!(scripts.len(), 2);
    for script in scripts {
        let module = EffectHost::default().load(script.as_bytes()).unwrap();
        let effect = &module.manifest().effects[0].id;
        let mut modules = Modules::new();
        let path = format!("{}/{effect}", module.id());
        modules.insert(module);
        let layer: Layer =
            serde_json::from_value(json!({ "id": "l", "effect": path, "fade": 0 })).unwrap();
        let scene = Scene {
            layers: vec![layer],
            ..common::scene()
        };
        let mut engine = Engine::new(scene, &common::room(), common::music(), &modules);
        for k in 0..30 {
            engine.render(f64::from(k) / 10.0);
        }
        assert_eq!(engine.faults(), [], "{path}");
    }
}
