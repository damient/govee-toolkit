//! The effect host: the manifest check, the faults, the host imports, and
//! the life of the effects through a live edit and a seek.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

#[path = "stage/common.rs"]
mod common;

use govee_toolkit_server::stage::{EffectHost, Engine, FaultKind, Layer, Limits, LoadError, Scene};
use serde_json::json;

fn layer(id: &str, effect: &str) -> Layer {
    serde_json::from_value(json!({ "id": id, "effect": effect, "fade": 0 })).unwrap()
}

fn scene(layers: Vec<Layer>) -> Scene {
    Scene {
        layers,
        ..common::scene()
    }
}

#[test]
fn reads_and_checks_the_manifest() {
    let module = EffectHost::default()
        .load(common::SCRIPT.as_bytes())
        .unwrap();
    assert_eq!(module.id(), "test");
    assert_eq!(module.manifest().effects.len(), 6);
    let bad = common::SCRIPT.replace("id = \"test\"", "id = \"Test\"");
    let err = EffectHost::default().load(bad.as_bytes()).unwrap_err();
    assert!(
        matches!(err, LoadError::Manifest(ref m) if m.contains("Test")),
        "{err}"
    );
    let err = EffectHost::default().load(b"not lua (").unwrap_err();
    assert!(matches!(err, LoadError::Compile(_)), "{err}");
    let err = EffectHost::default().load(b"error('boom', 0)").unwrap_err();
    assert!(
        matches!(err, LoadError::Run(ref m) if m.contains("boom")),
        "{err}"
    );
    let missing = common::SCRIPT.replace("function warm.pixel()", "function warm.paint()");
    let err = EffectHost::default().load(missing.as_bytes()).unwrap_err();
    assert!(
        matches!(err, LoadError::Manifest(ref m) if m.contains("pixel")),
        "{err}"
    );
    let err = EffectHost::default()
        .load(b"return { id = 'x', name = 'X', version = '1', effects = { { id = 'a', name = 'A', pixel = function() return os.time() end } } }")
        .map(|_| ());
    assert!(err.is_ok(), "the manifest check does not run the effect");
}

#[test]
fn an_empty_table_is_an_empty_list_and_no_default_is_unset() {
    let script = "return { id = 'x', name = 'X', version = '1', effects = { { id = 'a', name = 'A',
        params = {
            { key = 'colors', type = 'colors', default = {} },
            { key = 'at', type = 'times', default = {} },
            { key = 'on', type = 'event', optional = true },
            { key = 'stem', type = 'text', default = '' },
        },
        pixel = function() return nil end } } }";
    let module = EffectHost::default().load(script.as_bytes()).unwrap();
    let params = &module.manifest().effects[0].params;
    assert_eq!(params[0].default, json!([]));
    assert_eq!(params[1].default, json!([]));
    assert_eq!(params[2].default, json!(null));
    assert!(params[2].optional);
    let unset = script.replace("optional = true", "label = 'On'");
    let err = EffectHost::default().load(unset.as_bytes()).unwrap_err();
    assert!(
        matches!(err, LoadError::Manifest(ref m) if m.contains("set")),
        "{err}"
    );
}

#[test]
fn each_fault_stops_its_layer_alone() {
    let mut bad = layer("p", "test/warm");
    bad.params = json!({ "level": 3 }).as_object().cloned().unwrap();
    let layers = vec![
        layer("ok", "test/warm"),
        layer("spin", "test/spin"),
        layer("crash", "test/crash"),
        layer("refuse", "test/refuse"),
        layer("gone", "nope/warm"),
        layer("empty", ""),
        bad,
    ];
    let limits = Limits {
        frame: std::time::Duration::from_millis(5),
        ..Limits::default()
    };
    let mut modules = govee_toolkit_server::stage::Modules::new();
    modules.insert(
        EffectHost::new(limits)
            .load(common::SCRIPT.as_bytes())
            .unwrap(),
    );
    let mut engine = Engine::new(scene(layers), &common::room(), common::music(), &modules);
    let kinds = |e: &Engine| {
        e.faults()
            .iter()
            .map(|f| (f.layer.clone(), f.kind))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        kinds(&engine),
        [
            ("refuse".to_owned(), FaultKind::Create),
            ("gone".to_owned(), FaultKind::MissingEffect),
            ("p".to_owned(), FaultKind::Params)
        ]
    );
    assert_eq!(engine.faults()[0].message, "no");
    let out = engine.render(1.0).rgb().to_vec();
    assert!(
        out.iter().any(|b| *b > 0),
        "the layer that works still paints"
    );
    assert!(
        !kinds(&engine).contains(&("spin".to_owned(), FaultKind::Budget)),
        "one frame out of time skips the frame"
    );
    for i in 1..5 {
        engine.render(1.0 + f64::from(i) / 20.0);
    }
    let faults = kinds(&engine);
    assert!(faults.contains(&("spin".to_owned(), FaultKind::Budget)));
    assert!(faults.contains(&("crash".to_owned(), FaultKind::Error)));
    engine.seek(0.0);
    engine.render(0.5);
    assert_eq!(
        engine.faults().len(),
        5,
        "a seek does not bring back a stopped effect"
    );
}

#[test]
fn host_imports_reach_the_music() {
    let mut s = scene(vec![layer("k", "test/kicks")]);
    s.master.get_or_insert_default().attack = 0.0;
    s.lights.clear();
    let mut engine = Engine::new(s, &common::room(), common::music(), &common::modules());
    // 3 kicks: the effect paints red 0.3, the gain 0.9 makes it 0.27, and
    // round(255 * 0.27^(1 / 1.3)) = 93.
    let out = engine.render(1.0);
    assert_eq!(&out.rgb()[..3], [93, 0, 0]);
}

#[test]
fn a_live_edit_keeps_the_time_and_the_effects() {
    let mut engine = Engine::new(
        common::scene(),
        &common::room(),
        common::music(),
        &common::modules(),
    );
    for k in 0..=10 {
        engine.render(f64::from(k) / 10.0);
    }
    let before = engine.render(1.1).rgb().to_vec();
    let mut edited = common::scene();
    edited.layers[1].to = Some(3.5);
    engine.replace_scene(edited);
    let after = engine.render(1.2).rgb().to_vec();
    let mut fresh = Engine::new(
        common::scene(),
        &common::room(),
        common::music(),
        &common::modules(),
    );
    let cold = fresh.render(1.2).rgb().to_vec();
    assert_ne!(after, cold, "the low-pass keeps its state through the edit");
    assert!(before.iter().zip(&after).all(|(a, b)| a.abs_diff(*b) < 40));
    let mut gone = common::scene();
    gone.layers.clear();
    engine.replace_scene(gone);
    assert_eq!(engine.faults(), []);
}

#[test]
fn a_backward_time_is_a_seek() {
    let mut engine = Engine::new(
        common::scene(),
        &common::room(),
        common::music(),
        &common::modules(),
    );
    let first = engine.render(1.0).rgb().to_vec();
    engine.render(2.0);
    engine.seek(0.0);
    engine.render(0.0);
    let again = engine.render(1.0).rgb().to_vec();
    assert_eq!(first.len(), again.len());
    assert_eq!(engine.faults(), []);
}

#[test]
fn checks_a_scene() {
    let mut s = common::scene();
    assert_eq!(s.check(), Ok(()));
    s.layers[0].opacity = 2.0;
    assert_eq!(s.check().unwrap_err().path, "layers[0].opacity");
    let mut s = common::scene();
    s.layers[1].id = "a".to_owned();
    assert_eq!(s.check().unwrap_err().path, "layers[1].id");
    let mut s = common::scene();
    s.layers[0].effect = "warm".to_owned();
    assert_eq!(s.check().unwrap_err().path, "layers[0].effect");
    s.layers[0].effect = String::new();
    assert_eq!(s.check(), Ok(()));
    let mut s = common::scene();
    let mut palettes = s.palettes();
    palettes[0].stops = vec!["red".to_owned()];
    s.palettes = Some(palettes);
    assert_eq!(s.check().unwrap_err().path, "palettes[0].stops[0]");
    let round: Scene =
        serde_json::from_value(serde_json::to_value(common::scene()).unwrap()).unwrap();
    assert_eq!(round, common::scene());
}

#[test]
fn the_server_can_move_an_engine_to_a_thread() {
    fn send<T: Send>() {}
    fn shared<T: Send + Sync>() {}
    send::<Engine>();
    shared::<govee_toolkit_server::stage::Modules>();
    shared::<EffectHost>();
    shared::<govee_toolkit_server::stage::Music>();
}
