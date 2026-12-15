//! `expected.json` is the output of `engine.mjs` of the proof of concept, with
//! two fixed-color effects in place of `test/warm` and `test/cool`.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

#[path = "stage/common.rs"]
mod common;

use govee_toolkit_server::stage::{Engine, Modules};

const EXPECTED: &str = include_str!("stage/data/expected.json");

#[test]
fn frames_match_the_proof_of_concept() {
    let mut engine = common::engine();
    assert_eq!(engine.faults(), Vec::new());
    let expected: Vec<Vec<f64>> = serde_json::from_str(EXPECTED).unwrap();
    for row in expected {
        let t = row[0];
        let out = engine.render(t);
        let got: Vec<f64> = out.rgb().iter().map(|b| f64::from(*b)).collect();
        let diff = got
            .iter()
            .zip(&row[1..])
            .map(|(a, b)| (a - b).abs())
            .fold(0.0, f64::max);
        assert!(diff <= 1.0, "t = {t}: {got:?} != {:?}", &row[1..]);
    }
}

#[test]
fn output_splits_by_light() {
    let mut engine = common::engine();
    let out = engine.render(1.0);
    assert_eq!(out.rgb().len(), 12);
    assert_eq!(out.light("STRIP").map(<[u8]>::len), Some(9));
    assert_eq!(out.light("BULB").map(<[u8]>::len), Some(3));
    assert_eq!(out.light_at(1), out.light("BULB"));
    assert_eq!(out.light_at(2), None);
    let names: Vec<&str> = out.lights().map(|(d, _)| d).collect();
    assert_eq!(names, ["STRIP", "BULB"]);
}

#[test]
fn new_modules_render_in_the_held_scene() {
    let mut engine = Engine::new(
        common::scene(),
        &common::room(),
        common::music(),
        &Modules::new(),
    );
    assert_ne!(engine.faults(), Vec::new());
    engine.replace_modules(&common::modules());
    assert_eq!(engine.faults(), Vec::new());
}
