#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use serde_json::{Value, json};

use super::settings::{Settings, parse_color};

fn with(pointer: &str, value: Value) -> Result<Settings, String> {
    let mut body = serde_json::to_value(Settings::default()).unwrap();
    *body.pointer_mut(pointer).unwrap() = value;
    let settings: Settings = serde_json::from_value(body).map_err(|e| e.to_string())?;
    settings.check().map(|()| settings)
}

#[test]
fn the_defaults_are_valid_and_carry_every_key_of_the_contract() {
    let settings = Settings::default();
    settings.check().unwrap();
    let body = serde_json::to_value(&settings).unwrap();
    assert_eq!(body["version"], "0.1.0");
    assert_eq!(body["mode"], "screen");
    assert_eq!(body["lights"], json!([]));
    assert_eq!(body["brightness"], 100);
    assert_eq!(
        body["screen"]["grid"],
        json!({ "cols": 16, "rows": 9, "cells": [] })
    );
    assert_eq!(body["screen"]["room"], Value::Null);
    assert_eq!(body["screen"]["saturation"], 1.3);
    assert_eq!(body["screen"]["smoothing"], 0.4);
    assert_eq!(
        body["music"]["source"],
        json!({ "kind": "output", "id": null })
    );
    assert_eq!(body["music"]["palette"], json!(["#ff0044", "#00ccff"]));
}

#[test]
fn a_value_out_of_range_is_refused_with_its_field() {
    let cases = [
        ("/brightness", json!(101), "brightness"),
        ("/screen/grid/cols", json!(0), "screen.grid.cols"),
        ("/screen/grid/cols", json!(97), "screen.grid.cols"),
        ("/screen/grid/rows", json!(55), "screen.grid.rows"),
        ("/screen/saturation", json!(0.9), "screen.saturation"),
        ("/screen/saturation", json!(2.1), "screen.saturation"),
        ("/screen/smoothing", json!(0.96), "screen.smoothing"),
        ("/music/sensitivity", json!(101), "music.sensitivity"),
        ("/music/speed", json!(200), "music.speed"),
        ("/music/palette", json!([]), "music.palette"),
        ("/music/palette", json!(vec!["#000000"; 9]), "music.palette"),
        ("/music/palette", json!(["red"]), "music.palette[0]"),
        (
            "/light_brightness",
            json!({ "AA": 120 }),
            "light_brightness.AA",
        ),
        ("/version", json!("9.0.0"), "update govee-server"),
    ];
    for (pointer, value, field) in cases {
        let error = with(pointer, value.clone()).unwrap_err();
        assert!(error.contains(field), "{pointer} = {value}: {error}");
    }
}

#[test]
fn a_cell_stays_inside_the_grid_and_its_zones_go_up() {
    let cell = |col: u32, row: u32, from: u32, to: u32| json!([{ "col": col, "row": row, "device": "AA", "from": from, "to": to }]);
    with("/screen/grid/cells", cell(15, 8, 0, 3)).unwrap();
    let error = with("/screen/grid/cells", cell(16, 0, 0, 0)).unwrap_err();
    assert!(error.contains("cells[0].col"), "{error}");
    let error = with("/screen/grid/cells", cell(0, 9, 0, 0)).unwrap_err();
    assert!(error.contains("cells[0].row"), "{error}");
    let error = with("/screen/grid/cells", cell(0, 0, 3, 2)).unwrap_err();
    assert!(error.contains("cells[0].from"), "{error}");
}

#[test]
fn the_room_mapping_needs_a_room() {
    let error = with("/screen/mapping", json!("room")).unwrap_err();
    assert!(error.contains("`room`"), "{error}");
    let mut settings = with("/room", json!("room-1")).unwrap();
    settings.screen.mapping = super::settings::Mapping::Room;
    settings.check().unwrap();
    assert!(
        with("/room", json!(""))
            .unwrap_err()
            .contains("`room` is empty")
    );
}

#[test]
fn the_room_mapping_of_music_needs_a_room_and_an_older_file_takes_the_lights() {
    let error = with("/music/mapping", json!("room")).unwrap_err();
    assert!(error.contains("`room`"), "{error}");
    let body = serde_json::to_value(Settings::default()).unwrap();
    assert_eq!(body["music"]["mapping"], "lights");
    assert_eq!(body["music"]["direction"], "auto");
    let mut older = body;
    let music = older["music"].as_object_mut().unwrap();
    music.remove("mapping");
    music.remove("direction");
    let settings: Settings = serde_json::from_value(older).unwrap();
    assert_eq!(settings, Settings::default());
    assert!(with("/music/direction", json!("diagonal")).is_err());
    let across = with("/music/direction", json!("across")).unwrap();
    assert_eq!(across.music.direction, super::settings::Direction::Width);
}

#[test]
fn an_unknown_key_or_effect_is_refused() {
    assert!(with("/music/effect", json!("strobe")).is_err());
    assert!(with("/music/source/kind", json!("file")).is_err());
    let mut body = serde_json::to_value(Settings::default()).unwrap();
    body["dmx"] = json!(true);
    assert!(serde_json::from_value::<Settings>(body).is_err());
}

#[test]
fn the_level_of_a_light_is_the_global_level_times_its_own() {
    let mut settings = Settings {
        brightness: 50,
        ..Settings::default()
    };
    settings.light_brightness.insert("AA".to_owned(), 50);
    assert!((settings.level("AA") - 0.25).abs() < 1e-6);
    assert!((settings.level("BB") - 0.5).abs() < 1e-6);
}

#[test]
fn a_color_is_six_hex_digits_after_a_hash() {
    assert_eq!(parse_color("#FF0044"), Some([255, 0, 68]));
    assert_eq!(parse_color("ff0044"), None);
    assert_eq!(parse_color("#ff004"), None);
    assert_eq!(parse_color("#gg0044"), None);
}
