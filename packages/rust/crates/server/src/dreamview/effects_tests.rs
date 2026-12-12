#![allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::float_cmp)]

use super::color::Rgb;
use super::effects::{Look, State, render};
use super::settings::{Effect, Settings};
use super::source::{Analysis, BANDS};
use super::stub::analysis;

const DT: f32 = 1.0 / 30.0;

fn look(effect: Effect) -> Look {
    let mut settings = Settings::default();
    settings.music.effect = effect;
    settings.music.palette = vec!["#ff0000".to_owned(), "#0000ff".to_owned()];
    Look::of(&settings.music, &settings.palette())
}

fn sum(color: Rgb) -> f32 {
    color.iter().sum()
}

fn quiet(beats: u64) -> Analysis {
    Analysis {
        beats,
        ..Analysis::default()
    }
}

#[test]
fn spectrum_spreads_the_bands_over_the_zones_with_the_low_bands_first() {
    let look = look(Effect::Spectrum);
    let zones = render(&look, &mut State::default(), &analysis(1), 4, DT);
    assert_eq!(zones.len(), 4);
    assert!(sum(zones[0]) > sum(zones[3]));
    assert!(zones[0][0] > 200.0 && zones[0][2] < 1.0, "{:?}", zones[0]);
    assert!(zones[3][2] > zones[3][0], "{:?}", zones[3]);
    let many = render(&look, &mut State::default(), &analysis(1), BANDS * 2, DT);
    assert_eq!(many.len(), BANDS * 2);
    assert_eq!(
        render(&look, &mut State::default(), &quiet(0), 4, DT),
        vec![[0.0; 3]; 4]
    );
}

#[test]
fn pulse_flashes_the_whole_light_on_a_beat_then_fades() {
    let look = look(Effect::Pulse);
    let mut state = State::default();
    let first = render(&look, &mut state, &quiet(5), 3, DT);
    assert_eq!(first, vec![[0.0; 3]; 3], "the first tick counts no onset");
    let beat = render(&look, &mut state, &quiet(6), 3, DT);
    assert!(beat.iter().all(|c| *c == beat[0]));
    assert!(sum(beat[0]) > 250.0, "{:?}", beat[0]);
    let after = render(&look, &mut state, &quiet(6), 3, DT);
    assert!(sum(after[0]) < sum(beat[0]) && sum(after[0]) > 0.0);
    let next = render(&look, &mut state, &quiet(7), 3, DT);
    assert_ne!(next[0], beat[0], "each beat takes the next color");
}

#[test]
fn energy_fills_from_zone_zero_and_falls_at_the_speed() {
    let look = look(Effect::Energy);
    let mut state = State::default();
    let loud = Analysis {
        level: 0.5,
        ..Analysis::default()
    };
    let zones = render(&look, &mut state, &loud, 10, DT);
    assert!(zones[..5].iter().all(|c| sum(*c) > 0.0));
    assert!(zones[5..].iter().all(|c| sum(*c) == 0.0));
    let zones = render(&look, &mut state, &quiet(0), 10, DT);
    assert!(sum(zones[4]) > 0.0, "the meter falls over time");
    for _ in 0..60 {
        render(&look, &mut state, &quiet(0), 10, DT);
    }
    assert_eq!(
        render(&look, &mut state, &quiet(0), 10, DT),
        vec![[0.0; 3]; 10]
    );
}

#[test]
fn wave_moves_the_palette_along_the_light_faster_with_the_level() {
    let look = look(Effect::Wave);
    let level = |level: f32| Analysis {
        level,
        ..Analysis::default()
    };
    let mut slow = State::default();
    let mut fast = State::default();
    let start = render(&look, &mut slow, &level(0.0), 8, DT);
    render(&look, &mut fast, &level(1.0), 8, DT);
    assert!(start.iter().all(|c| sum(*c) > 0.0), "the wave stays lit");
    let a = render(&look, &mut slow, &level(0.0), 8, DT);
    let b = render(&look, &mut fast, &level(1.0), 8, DT);
    assert_ne!(a, start);
    assert!(sum(b[0]) > sum(a[0]), "the level makes it brighter");
}

#[test]
fn flash_lights_a_group_of_zones_on_each_beat() {
    let look = look(Effect::Flash);
    let mut state = State::seeded(42);
    assert_eq!(
        render(&look, &mut state, &quiet(0), 8, DT),
        vec![[0.0; 3]; 8]
    );
    let lit = render(&look, &mut state, &quiet(1), 8, DT);
    assert_eq!(lit.iter().filter(|c| sum(**c) > 200.0).count(), 2);
    let faded = render(&look, &mut state, &quiet(1), 8, DT);
    let total = |zones: &[Rgb]| zones.iter().map(|c| sum(*c)).sum::<f32>();
    assert!(total(&faded) < total(&lit) && total(&faded) > 0.0);
}

#[test]
fn the_sensitivity_scales_the_input() {
    let mut settings = Settings::default();
    settings.music.sensitivity = 0;
    let low = Look::of(&settings.music, &settings.palette());
    settings.music.sensitivity = 100;
    let high = Look::of(&settings.music, &settings.palette());
    let input = analysis(1);
    let dim = render(&low, &mut State::default(), &input, 4, DT);
    let bright = render(&high, &mut State::default(), &input, 4, DT);
    assert!(sum(bright[3]) > sum(dim[3]));
}
