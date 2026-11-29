//! The compositing of the engine against `engine.mjs` of the proof of
//! concept. `tests/data/expected.json` is the output of `engine.mjs` for
//! `scene.json` and `music.json`, with two fixed-color effects in place of
//! `test/warm` and `test/cool`: one row per frame, `t` then the RGB bytes of
//! the strip and of the bulb.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

#[path = "stage/common.rs"]
mod common;

use govee_toolkit_server::stage::fx::abi::PaletteState;
use govee_toolkit_server::stage::math::{Timeline, blend, envelope, step, to_byte};
use govee_toolkit_server::stage::{Blend, Engine, Fade, PaletteEntry};

const EXPECTED: &str = include_str!("stage/data/expected.json");

#[test]
fn frames_match_the_proof_of_concept() {
    let mut engine = Engine::new(
        common::scene(),
        &common::room(),
        common::music(),
        &common::modules(),
    );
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
    let mut engine = Engine::new(
        common::scene(),
        &common::room(),
        common::music(),
        &common::modules(),
    );
    let out = engine.render(1.0);
    assert_eq!(out.rgb().len(), 12);
    assert_eq!(out.light("STRIP").map(<[u8]>::len), Some(9));
    assert_eq!(out.light("BULB").map(<[u8]>::len), Some(3));
    let names: Vec<&str> = out.lights().map(|(d, _)| d).collect();
    assert_eq!(names, ["STRIP", "BULB"]);
}

#[test]
fn envelope_fades_in_and_out() {
    let f = Fade::Pair([0.5, 1.0]);
    assert!((envelope(1.0, Some(2.0), f, 1.0, 0.5)).abs() < 1e-12);
    assert!((envelope(1.0, Some(2.0), f, 1.0, 0.75) - 0.5).abs() < 1e-12);
    assert!((envelope(1.0, Some(2.0), f, 0.8, 1.5) - 0.8).abs() < 1e-12);
    assert!((envelope(1.0, Some(2.0), f, 1.0, 2.25) - 0.75).abs() < 1e-12);
    assert!(envelope(1.0, Some(2.0), f, 1.0, 3.01).abs() < 1e-12);
    assert!((envelope(1.0, None, Fade::Both(0.0), 1.0, 1e6) - 1.0).abs() < 1e-12);
    assert!(envelope(1.0, None, Fade::Both(0.0), 1.0, 0.999).abs() < 1e-12);
}

#[test]
fn blends_follow_their_formulas() {
    let close = |a: f32, b: f32| (a - b).abs() < 1e-6;
    assert!(close(blend(Blend::Screen, 0.5, 0.5, 1.0), 0.75));
    assert!(close(blend(Blend::Screen, 0.5, 2.0, 1.0), 1.0));
    assert!(close(blend(Blend::Add, 0.5, 0.5, 0.5), 0.75));
    assert!(close(blend(Blend::Max, 0.5, 0.8, 0.5), 0.5));
    assert!(close(blend(Blend::Max, 0.3, 0.8, 0.5), 0.4));
    assert!(close(blend(Blend::Over, 0.2, 1.0, 0.25), 0.4));
}

#[test]
fn low_pass_and_bytes() {
    assert!((step(0.07, 0.07) - (1.0 - (-1.0f32).exp())).abs() < 1e-6);
    assert!((step(0.1, 0.0) - 1.0).abs() < 1e-6);
    assert_eq!(to_byte(1.0, 1.3), 255);
    assert_eq!(to_byte(0.0, 1.3), 0);
    assert_eq!(to_byte(-1.0, 1.3), 0);
    assert_eq!(to_byte(2.0, 1.3), 255);
    // round(255 * 0.5^(1 / 1.3)) = 150, as `toByte` of color.mjs.
    assert_eq!(to_byte(0.5, 1.3), 150);
}

#[test]
fn palette_timeline_crosses_over_its_fade() {
    let entry = |from: f64, stops: &str| PaletteEntry {
        from,
        fade: 2.0,
        stops: vec![stops.to_owned()],
    };
    let tl = Timeline::new(&[entry(10.0, "#0000ff"), entry(0.0, "#ff0000")]);
    let mut s = PaletteState::default();
    tl.state(-1.0, &mut s);
    assert_eq!(
        (s.current.clone(), s.previous.len(), s.mix),
        (vec![[1.0, 0.0, 0.0]], 0, 1.0)
    );
    tl.state(11.0, &mut s);
    assert_eq!(s.current, vec![[0.0, 0.0, 1.0]]);
    assert_eq!(s.previous, vec![[1.0, 0.0, 0.0]]);
    assert!((s.mix - 0.5).abs() < 1e-6);
    tl.state(12.5, &mut s);
    assert!(s.previous.is_empty() && (s.mix - 1.0).abs() < 1e-6);
}
