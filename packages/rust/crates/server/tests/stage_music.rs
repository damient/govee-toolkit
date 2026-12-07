//! The reads of the music data. The expected values come from
//! `features.mjs` of the proof of concept, run on
//! `tests/stage/data/music.json`.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

#[path = "stage/common.rs"]
mod common;

use govee_toolkit_server::stage::fx::{Band, FrameState, Grid};
use govee_toolkit_server::stage::{Music, MusicData};

fn close(a: f32, b: f64) -> bool {
    (f64::from(a) - b).abs() < 1e-5
}

fn grid(g: Grid, index: i32, phase: f64, total: f64) {
    assert_eq!(g.index, index);
    let close = |a: f64, b: f64| (a - b).abs() < 1e-9;
    assert!(close(g.phase, phase) && close(g.total, total), "{g:?}");
}

#[test]
fn bands_grids_and_chroma_at_a_time() {
    let m = common::music();
    let mut s = FrameState::default();
    m.fill(1.23, &mut s);
    assert!(close(s.bands.get(Band::Bass), 0.385_882_36));
    assert!(close(s.bands.get(Band::Sub), 0.627_058_85));
    assert!(close(s.bands.get(Band::Rms), 0.682_352_96));
    assert!(
        close(s.bands.get(Band::Mid), 0.0),
        "a missing band reads as silence"
    );
    assert!(close(s.spectrum[0], 0.337_647_07) && close(s.spectrum[1], 0.758_823_54));
    grid(s.beat, 2, 0.46, 2.46);
    grid(s.bar, 0, 0.615, 0.615);
    assert!(close(s.chroma[0], 0.235_294_12) && close(s.chroma[11], 0.666_666_7));
    assert!(close(s.period, 0.5) && close(s.tempo, 120.0));
    m.fill(3.9, &mut s);
    grid(s.bar, 1, 0.95, 1.95);
}

#[test]
fn grid_before_the_first_beat() {
    let m = common::music();
    let mut s = FrameState::default();
    // `fill` clamps the time to 0, as `feat.at(Math.max(0, t))`.
    m.fill(-0.3, &mut s);
    grid(s.beat, 0, 0.0, 0.0);
    let mut data: MusicData = serde_json::from_str(common::MUSIC).unwrap();
    data.beats = vec![0.5, 1.0];
    let late = Music::new(data).unwrap();
    late.fill(0.3, &mut s);
    grid(s.beat, -1, 0.6, -0.4);
    // Many periods before the first beat, the phase stays 0 to 1.
    let mut data: MusicData = serde_json::from_str(common::MUSIC).unwrap();
    data.beats = vec![5.0, 5.5];
    let intro = Music::new(data).unwrap();
    intro.fill(0.3, &mut s);
    let phase = s.beat.phase;
    assert!((phase - 0.6).abs() < 1e-9, "{:?}", s.beat);
}

#[test]
fn silent_music_has_no_beat_and_no_band() {
    let m = Music::silent(30.0);
    assert!((m.duration() - 30.0).abs() < 1e-9);
    let mut s = FrameState::default();
    m.fill(1.25, &mut s);
    assert!(s.bands.0.iter().all(|b| *b == 0.0));
    // The grid runs at 120 BPM, with no mark.
    grid(s.beat, -1, 0.5, 2.5);
    let mut events = Vec::new();
    for kind in ["beat", "bar", "kick"] {
        m.events(kind, 0.0, 30.0, &mut events);
        assert!(events.is_empty(), "{kind}");
    }
}

#[test]
fn events_scale_the_kicks_and_add_beats() {
    let m = common::music();
    let mut out = Vec::new();
    m.events("kick", 0.0, 4.0, &mut out);
    let kicks: Vec<(f64, f32, u32)> = out.iter().map(|e| (e.t, e.strength, e.index)).collect();
    assert_eq!(kicks.len(), 3);
    assert!(close(kicks[0].1, 0.560_784_35));
    assert!(close(kicks[1].1, 0.8) && close(kicks[2].1, 0.6));
    m.events("beat", 0.9, 2.0, &mut out);
    let beats: Vec<(f64, u32)> = out.iter().map(|e| (e.t, e.index)).collect();
    assert_eq!(beats, [(1.0, 2), (1.5, 3), (2.0, 4)]);
    m.events("bar", -1.0, 0.0, &mut out);
    assert_eq!(out.len(), 1, "the range is (t0, t1]");
    m.events("snare", 0.0, 4.0, &mut out);
    assert_eq!(out, []);
}

#[test]
fn notes_overlap_the_range() {
    let m = common::music();
    let mut out = Vec::new();
    m.notes("bass", 2.0, 2.1, &mut out);
    let midi: Vec<f32> = out.iter().map(|n| n.midi).collect();
    assert_eq!(
        midi,
        [43.0],
        "a long note that started before the range sounds in it"
    );
    m.notes("bass", 0.3, 1.0, &mut out);
    assert_eq!(out.len(), 3);
}

#[test]
fn words_match_whole_and_last_200_ms() {
    let m = common::music();
    let mut out = Vec::new();
    m.words("HEY|nope", 0.0, 4.0, &mut out);
    assert_eq!(
        out.iter().map(|w| (w.t0, w.end)).collect::<Vec<_>>(),
        [(1.0, 1.3)]
    );
    m.words("", 2.55, 2.6, &mut out);
    assert_eq!(out.len(), 1);
    assert!((out[0].end - 2.6).abs() < 1e-9, "end is t0 + 0.2 at least");
    m.words("he", 0.0, 4.0, &mut out);
    assert_eq!(out, []);
    assert_eq!(m.word_spans("hey", &[[3.0, 3.5]]), [(1.0, 1.3), (3.0, 3.5)]);
    assert_eq!(m.word_spans("", &[]), []);
}

#[test]
fn checks_the_data() {
    let mut data: MusicData = serde_json::from_str(common::MUSIC).unwrap();
    data.series.bands.remove("rms");
    assert_eq!(Music::new(data).unwrap_err().path, "series.rms");
    let mut data: MusicData = serde_json::from_str(common::MUSIC).unwrap();
    data.version = 2;
    assert!(Music::new(data).is_err());
    let info = common::music().info().clone();
    assert_eq!(info.sections.len(), 2);
    assert_eq!(info.key.map(|k| k.pitch_class), Some(9));
}
