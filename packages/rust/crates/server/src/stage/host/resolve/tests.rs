//! The expected values follow `source`, `thinner` and `origin` of the
//! proof of concept (`effects.mjs`) on the same data.

#![allow(clippy::unwrap_used)]

use std::sync::Arc;

use mlua::LuaSerdeExt;
use serde_json::json;

use super::{Room, Words};
use crate::stage::host::{Limits, vm};
use crate::stage::music::{Music, MusicData};

/// Beats each 0.5 s, `bass` at 0.2, two kicks and three words.
fn lua() -> mlua::Lua {
    let data: MusicData = serde_json::from_value(json!({
        "version": 1, "duration": 4, "fps": 10, "tempo": 120,
        "beats": [0, 0.5, 1, 1.5, 2, 2.5, 3, 3.5], "downbeats": [0, 2],
        "series": { "rms": vec![0; 40], "bass": vec![51; 40] },
        "events": { "kick": [[0.5, 1], [1, 0.5]] },
        "words": [
            { "t0": 1, "t1": 1.2, "text": "wow" },
            { "t0": 2, "t1": 2.3, "text": "yeah" },
            { "t0": 3, "t1": 3.1, "text": "wow" }
        ]
    }))
    .unwrap();
    let music = Arc::new(Music::new(data).unwrap());
    let lua = vm::new(Limits::default(), Some(music)).unwrap();
    lua.set_app_data(Room {
        centers: [("A", [1.0, 0.0, 0.0]), ("B", [0.0, 2.0, 0.0])]
            .map(|(k, v)| (k.to_owned(), v))
            .into(),
        center: [2.0, 2.0, 1.0],
        cycle: vec!["A".to_owned(), "B".to_owned()],
    });
    lua
}

/// Runs `code`, which returns a flat list of numbers.
fn run(lua: &mlua::Lua, code: &str) -> Vec<f64> {
    let v = lua.load(code).eval::<mlua::Value>().unwrap();
    lua.from_value(v).unwrap()
}

fn close(got: &[f64], want: &[f64]) {
    assert_eq!(got.len(), want.len(), "{got:?}");
    for (g, w) in got.iter().zip(want) {
        assert!((g - w).abs() < 1e-6, "{got:?} against {want:?}");
    }
}

const FLAT: &str = "local function flat(es)\n\
      local out = {}\n\
      for _, e in es do table.insert(out, e.t) table.insert(out, e.strength) \
      table.insert(out, e.index) end\n\
      return out\n\
    end\n";

#[test]
fn a_kind_reads_the_events_of_the_music() {
    let lua = lua();
    let flat = |code: &str| run(&lua, &format!("{FLAT}return flat({code})"));
    // The kick times min(1, 2.2 * 0.2).
    close(
        &flat("events('kick', 0, 1)"),
        &[0.5, 0.44, 0.0, 1.0, 0.22, 1.0],
    );
    close(
        &flat("events('beat', 0.5, 1.5)"),
        &[1.0, 1.0, 2.0, 1.5, 1.0, 3.0],
    );
    close(&flat("events('bar', 0, 4)"), &[2.0, 1.0, 1.0]);
    close(&flat("events('snare', 0, 4)"), &[]);
}

#[test]
fn a_list_gives_its_events_and_a_strength_of_1() {
    let lua = lua();
    let got = run(
        &lua,
        &format!("{FLAT}return flat(events({{ {{ 0.5, 0.3 }}, {{ 1.2 }}, {{ 3 }} }}, 0.5, 3))"),
    );
    close(&got, &[1.2, 1.0, 1.0, 3.0, 1.0, 2.0]);
}

#[test]
fn words_give_an_event_at_the_start_of_each_word_and_each_add() {
    let lua = lua();
    let on = "local on = { words = 'WOW', add = { { 2.5, 2.8 } } }\n";
    let got = run(&lua, &format!("{FLAT}{on}return flat(events(on, 0, 2.5))"));
    close(&got, &[1.0, 1.0, 0.0, 2.5, 1.0, 1.0]);
    let got = run(&lua, &format!("{FLAT}{on}return flat(events(on, 2.5, 4))"));
    close(&got, &[3.0, 1.0, 2.0]);
    let got = run(
        &lua,
        &format!("{FLAT}return flat(events({{ add = {{ {{ 2, 3 }} }} }}, 0, 4))"),
    );
    close(&got, &[2.0, 1.0, 0.0]);
    assert_eq!(lua.app_data_ref::<Words>().unwrap().0.len(), 2);
}

#[test]
fn thinner_keeps_one_event_per_gap() {
    let lua = lua();
    let keep = |gap: &str, times: &str| {
        run(
            &lua,
            &format!(
                "local keep = thinner({gap})\nlocal out = {{}}\n\
                 for _, t in {{ {times} }} do table.insert(out, keep({{ t = t }}) and 1 or 0) end\n\
                 return out"
            ),
        )
    };
    // 'beat' is 0.9 period: 0.45 s.
    close(
        &keep("'beat'", "1, 1.2, 1.5, 1.9, 2"),
        &[1.0, 0.0, 1.0, 0.0, 1.0],
    );
    // 'bar' is 3.6 period: 1.8 s.
    close(&keep("'bar'", "1, 2, 3"), &[1.0, 0.0, 1.0]);
    close(&keep("0.25", "1, 1.2, 1.25"), &[1.0, 0.0, 1.0]);
    close(&keep("'0.25'", "1, 1.2, 1.25"), &[1.0, 0.0, 1.0]);
    close(&keep("''", "1, 1, 1"), &[1.0, 1.0, 1.0]);
    close(&keep("nil", "1, 1, 1"), &[1.0, 1.0, 1.0]);
    assert!(lua.load("thinner('often')").exec().is_err());
}

#[test]
fn origin_resolves_a_light_the_center_the_cycle_and_a_point() {
    let lua = lua();
    let at = |args: &str| {
        run(
            &lua,
            &format!("local p = origin({args}) return {{ p.x, p.y, p.z }}"),
        )
    };
    close(&at("'cycle', 0"), &[1.0, 0.0, 0.0]);
    close(&at("'cycle', 1"), &[0.0, 2.0, 0.0]);
    close(&at("'cycle', 2"), &[1.0, 0.0, 0.0]);
    close(&at("nil, 3"), &[0.0, 2.0, 0.0]);
    close(&at("'B', 0"), &[0.0, 2.0, 0.0]);
    close(&at("'center'"), &[2.0, 2.0, 1.0]);
    close(&at("'gone'"), &[2.0, 2.0, 1.0]);
    close(&at("{ 0.5, 1, 1.5 }, 7"), &[0.5, 1.0, 1.5]);
    lua.set_app_data(Room {
        center: [2.0, 2.0, 1.0],
        ..Room::default()
    });
    close(&at("'cycle', 4"), &[2.0, 2.0, 1.0]);
}
