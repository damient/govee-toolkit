#![allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::float_cmp)]

use super::color::Rgb;
use super::effects::{Glide, Look, State, render};
use super::settings::{Effect, Settings};
use super::source::Analysis;

const DT: f32 = 1.0 / 30.0;

const ALL: [Effect; 15] = [
    Effect::Pulse,
    Effect::Level,
    Effect::Flash,
    Effect::Keys,
    Effect::Sweep,
    Effect::Bloom,
    Effect::Glide,
    Effect::Mosaic,
    Effect::Orbit,
    Effect::Sparks,
    Effect::Ripple,
    Effect::Bounce,
    Effect::Chase,
    Effect::PingPong,
    Effect::Rotate,
];

fn look_with(effect: Effect, sensitivity: u8, speed: u8) -> Look {
    let mut settings = Settings::default();
    settings.music.effect = effect;
    settings.music.sensitivity = sensitivity;
    settings.music.speed = speed;
    settings.music.palette = vec!["#ff0000".to_owned(), "#0000ff".to_owned()];
    Look::of(&settings.music, &settings.palette())
}

fn look(effect: Effect) -> Look {
    look_with(effect, 50, 50)
}

fn sum(color: Rgb) -> f32 {
    color.iter().sum()
}

fn total(zones: &[Rgb]) -> f32 {
    zones.iter().map(|c| sum(*c)).sum()
}

fn at(beats: u64, energy: f32) -> Analysis {
    Analysis {
        beats,
        energy,
        ..Analysis::default()
    }
}

/// `ticks` ticks with a beat every `every` ticks (none for 0), and the frames.
fn run(look: &Look, state: &mut State, zones: usize, ticks: usize, every: usize) -> Vec<Vec<Rgb>> {
    (0..ticks)
        .map(|tick| {
            let beats = tick.checked_div(every).unwrap_or(0) as u64;
            #[allow(clippy::cast_precision_loss)]
            let energy = 0.2 + (beats % 8) as f32 * 0.1;
            render(look, state, &at(beats, energy), zones, DT)
        })
        .collect()
}

#[test]
fn every_effect_draws_every_zone_in_range_and_moves_on_beats() {
    for effect in ALL {
        for zones in [1, 3, 12, 20, 50, 120] {
            let look = look(effect);
            let mut state = State::seeded(7);
            let frames = run(&look, &mut state, zones, 300, 9);
            for frame in &frames {
                assert_eq!(frame.len(), zones, "{effect:?} {zones}");
                assert!(
                    frame.iter().flatten().all(|c| (0.0..=255.01).contains(c)),
                    "{effect:?} {zones}: {frame:?}"
                );
            }
            let lit = frames.iter().any(|frame| total(frame) > 0.0);
            assert!(lit, "{effect:?} {zones} never lights");
            let moves = frames.windows(2).filter(|pair| pair[0] != pair[1]).count();
            assert!(
                zones < 3 || moves > 10,
                "{effect:?} {zones}: {moves} changes"
            );
            // A long silence runs the idle animation without a fault.
            let idle = run(&look, &mut state, zones, 600, 0);
            assert!(idle.iter().all(|frame| frame.len() == zones));
        }
    }
}

#[test]
fn pulse_lights_the_whole_light_in_the_next_color_and_falls_to_a_tenth() {
    let look = look(Effect::Pulse);
    let mut state = State::default();
    render(&look, &mut state, &at(0, 0.0), 4, DT);
    let mut frames = Vec::new();
    for _ in 0..30 {
        frames.push(render(&look, &mut state, &at(1, 0.5), 4, DT));
    }
    assert!(
        frames.iter().all(|f| f.iter().all(|c| *c == f[0])),
        "one color"
    );
    assert!(frames.iter().all(|f| f[0][2] == 0.0), "the first color");
    assert!(
        frames.iter().any(|f| f[0][0] > 220.0),
        "rises to about full"
    );
    let last = frames.last().unwrap()[0];
    assert!(
        (last[0] - 25.5).abs() < 13.0,
        "falls to about 10%: {last:?}"
    );
    let next = render(&look, &mut state, &at(2, 1.0), 4, DT);
    assert!(
        next[0][2] > 0.0 && next[0][0] == 0.0,
        "the next color: {:?}",
        next[0]
    );
    for _ in 0..90 {
        render(&look, &mut state, &at(2, 1.0), 4, DT);
    }
    let idle = render(&look, &mut state, &at(2, 1.0), 4, DT);
    assert!(
        (sum(idle[0]) - 25.5).abs() < 1.0,
        "idle at 10%: {:?}",
        idle[0]
    );
}

#[test]
fn a_higher_sensitivity_makes_the_rise_shorter() {
    let rise = |sensitivity| {
        let look = look_with(Effect::Pulse, sensitivity, 50);
        let mut state = State::default();
        render(&look, &mut state, &at(0, 0.0), 4, DT);
        (1..60)
            .find(|_| render(&look, &mut state, &at(1, 0.0), 4, DT)[0][0] > 250.0)
            .unwrap_or(60)
    };
    assert!(rise(100) < rise(50) && rise(50) < rise(0));
}

#[test]
fn a_higher_speed_makes_the_waits_shorter() {
    let moves = |speed| {
        let look = look_with(Effect::Bounce, 50, speed);
        let frames = run(&look, &mut State::default(), 30, 60, 0);
        frames.windows(2).filter(|pair| pair[0] != pair[1]).count()
    };
    assert!(moves(100) > moves(50) && moves(50) > moves(0));
}

#[test]
fn level_fills_from_zone_zero_to_the_energy_of_the_beat() {
    let look = look(Effect::Level);
    let mut state = State::default();
    render(&look, &mut state, &at(0, 0.0), 10, DT);
    let mut highest = 0;
    for _ in 0..40 {
        let frame = render(&look, &mut state, &at(1, 0.5), 10, DT);
        let lit = frame.iter().take_while(|c| sum(**c) > 0.0).count();
        assert!(frame[lit..].iter().all(|c| sum(*c) == 0.0), "{frame:?}");
        highest = highest.max(lit);
    }
    assert_eq!(highest, 6, "zones 0 to 5");
}

#[test]
fn an_older_effect_name_reads_as_its_replacement() {
    for (old, new) in [
        ("pulse", Effect::Pulse),
        ("flash", Effect::Flash),
        ("wave", Effect::Glide),
        ("spectrum", Effect::Sweep),
        ("energy", Effect::Level),
    ] {
        let read: Effect = serde_json::from_str(&format!("\"{old}\"")).unwrap();
        assert_eq!(read, new);
    }
    assert_eq!(serde_json::to_string(&Effect::Sweep).unwrap(), "\"sweep\"");
}

#[test]
fn one_zone_fades_to_the_next_color_on_a_beat_whatever_the_effect() {
    for effect in ALL {
        let look = look(effect);
        let mut state = State::default();
        let first = render(&look, &mut state, &at(0, 0.0), 1, DT)[0];
        assert!(
            first[0] > 0.0 && first[2] == 0.0,
            "{effect:?}: the first color"
        );
        let frames: Vec<Rgb> = (0..60)
            .map(|tick| render(&look, &mut state, &at(1 + tick / 30, 1.0), 1, DT)[0])
            .collect();
        let jump = frames
            .windows(2)
            .map(|pair| (pair[1][2] - pair[0][2]).abs())
            .fold(0.0, f32::max);
        assert!(jump < 60.0, "{effect:?}: no jump to the next color, {jump}");
        let last = frames.last().unwrap();
        assert!(
            last[2] > 20.0 * last[0],
            "{effect:?}: the next color, {last:?}"
        );
        assert!(
            frames
                .iter()
                .all(|c| c.iter().copied().fold(0.0, f32::max) > 130.0),
            "{effect:?}: lit"
        );
    }
}

#[test]
fn a_glide_takes_a_new_color_twice_a_second_and_fades_to_it() {
    let mut glide = Glide::default();
    assert_eq!(glide.next([255.0, 0.0, 0.0], DT), [255.0, 0.0, 0.0]);
    let blue = [0.0, 0.0, 255.0];
    let frames: Vec<Rgb> = (0..30).map(|_| glide.next(blue, DT)).collect();
    assert!(
        frames[..13].iter().all(|c| c[0] > 254.9 && c[2] < 0.1),
        "holds until the next color"
    );
    let fade = &frames[15..];
    assert!(
        fade.windows(2).all(|pair| pair[1][2] > pair[0][2]),
        "fades: {fade:?}"
    );
    assert!(
        fade.windows(2).all(|pair| pair[1][2] - pair[0][2] < 30.0),
        "no jump"
    );
}

#[test]
fn chase_moves_one_zone_on_each_beat_and_holds_between_beats() {
    let look = look(Effect::Chase);
    let mut state = State::seeded(3);
    let brightest = |frame: &[Rgb]| {
        (0..frame.len())
            .max_by(|a, b| sum(frame[*a]).total_cmp(&sum(frame[*b])))
            .unwrap()
    };
    render(&look, &mut state, &at(0, 0.8), 4, DT);
    let mut seen = Vec::new();
    for beat in 1..=5 {
        let frame = render(&look, &mut state, &at(beat, 0.8), 4, DT);
        seen.push(brightest(&frame));
        let held = render(&look, &mut state, &at(beat, 0.8), 4, DT);
        assert_eq!(brightest(&held), *seen.last().unwrap());
    }
    assert_eq!(seen, vec![0, 1, 2, 3, 0]);
}
