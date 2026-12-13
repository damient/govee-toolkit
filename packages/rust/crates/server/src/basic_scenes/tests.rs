#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use axum::http::StatusCode;
use serde_json::{Value, json};

use super::*;
use crate::store::{slot, valid};

fn list(values: Value) -> Result<Vec<BasicScene>, String> {
    valid(serde_json::from_value(values).map_err(|e| e.to_string())?)
}

fn light(fields: Value) -> Value {
    let mut light = json!({ "device": "AA:BB:CC:DD:EE:01" });
    if let (Some(base), Value::Object(more)) = (light.as_object_mut(), fields) {
        base.extend(more);
    }
    light
}

#[test]
fn a_scene_holds_the_state_of_each_light() {
    let on = light(json!({ "on": true, "brightness": 40, "color": "#ff0000" }));
    let drawn =
        json!({ "device": "AA:BB:CC:DD:EE:02", "on": true, "drawing": ["#ff0000", "#000000"] });
    let unknown = json!({ "device": "AA:BB:CC:DD:EE:03" });
    let scene = json!([{ "name": "Evening", "room": "living", "lights": [on, drawn, unknown] }]);
    let scenes = list(scene).unwrap();
    assert_eq!(scenes[0].id, "scene-1");
    assert_eq!(scenes[0].lights.len(), 3);
    // Studio reads a missing key, not `null`, for every light and no track.
    let lone = list(json!([{ "name": "A", "lights": [light(json!({}))] }])).unwrap();
    let written = serde_json::to_value(&lone[0]).unwrap();
    assert!(written.get("room").is_none() && written.get("track").is_none());
    assert_eq!(written["favorite"], false);
}

#[test]
fn a_scene_holds_a_scene_a_music_effect_and_a_paint_of_zones() {
    let scene = light(json!({ "on": true, "scene": "2867", "hue": 120 }));
    let music = json!({ "device": "AA:BB:CC:DD:EE:02", "on": true,
        "music": { "effect": 3, "sensitivity": 80, "color": "#ff0000" } });
    let zones = json!({ "device": "AA:BB:CC:DD:EE:03", "on": true,
        "zones": { "colors": ["#ff0000", "#0000ff"], "gradient": true } });
    let scenes = list(json!([{ "name": "Nature", "lights": [scene, music, zones] }])).unwrap();
    let written = serde_json::to_value(&scenes[0]).unwrap();
    assert_eq!(written["lights"][0]["hue"], 120);
    assert_eq!(
        written["lights"][1]["music"],
        json!({ "effect": 3, "sensitivity": 80, "color": "#ff0000" })
    );
    assert_eq!(written["lights"][2]["zones"]["gradient"], true);
}

#[test]
fn a_scene_refuses_a_look_that_cannot_play() {
    let one = |light: Value| json!([{ "name": "A", "lights": [light] }]);
    assert!(list(one(light(json!({ "scene": "" })))).is_err());
    assert!(list(one(light(json!({ "hue": 30 })))).is_err());
    assert!(list(one(light(json!({ "zones": { "colors": [] } })))).is_err());
    assert!(list(one(light(json!({ "music": { "effect": 1, "x": 1 } })))).is_err());
}

#[test]
fn a_scene_refuses_a_value_out_of_range() {
    let one = |light: Value| json!([{ "name": "A", "lights": [light] }]);
    assert!(list(one(light(json!({ "brightness": 101 })))).is_err());
    assert!(list(one(light(json!({ "kelvin": 20 })))).is_err());
    assert!(list(one(light(json!({ "drawing": [] })))).is_err());
    assert!(list(one(light(json!({ "color": "red" })))).is_err());
    assert!(list(one(light(json!({ "x": 1 })))).is_err());
    assert!(list(json!([{ "name": "A", "lights": [] }])).is_err());
    let twice = json!([{ "name": "A", "lights": [light(json!({})), light(json!({}))] }]);
    assert!(list(twice).is_err());
}

#[test]
fn only_a_scene_with_a_track_repeats() {
    let lights = [light(json!({ "on": false }))];
    let with = json!([{ "name": "A", "track": "rain", "repeat": true, "lights": lights }]);
    assert!(list(with).is_ok());
    let without = json!([{ "name": "A", "repeat": true, "lights": lights }]);
    assert!(list(without).is_err());
    let bad = json!([{ "name": "A", "track": "../x", "lights": lights }]);
    assert!(list(bad).is_err());
}

#[test]
fn an_edit_changes_one_scene_of_the_server() {
    let store = Store::default();
    let add = |name: &str| {
        let scene: BasicScene =
            serde_json::from_value(json!({ "name": name, "lights": [light(json!({}))] })).unwrap();
        store.edit(move |list| {
            list.push(scene);
            Ok(())
        })
    };
    add("A").unwrap();
    add("B").unwrap();
    assert_eq!(add(" ").unwrap_err().0, StatusCode::BAD_REQUEST);
    let scenes = store
        .edit(|list| {
            slot(list, "scene-1")?;
            list.retain(|scene| scene.id != "scene-1");
            Ok(())
        })
        .unwrap()
        .unwrap();
    assert_eq!(scenes.scenes[0].name, "B");
    assert_eq!(add("C").unwrap().unwrap().scenes[1].id, "scene-3");
    let missing = store.edit(|list| slot(list, "scene-1").map(|_| ()));
    assert_eq!(missing.unwrap_err().0, StatusCode::NOT_FOUND);
}

#[test]
fn the_active_scene_names_a_scene_and_a_delete_clears_it() {
    let store = Store::default();
    let scene: BasicScene =
        serde_json::from_value(json!({ "name": "A", "lights": [light(json!({}))] })).unwrap();
    store
        .edit(move |list| {
            list.push(scene);
            Ok(())
        })
        .unwrap();
    let missing = store.activate(Some("scene-9".to_owned()));
    assert_eq!(missing.unwrap_err().0, StatusCode::NOT_FOUND);
    let active = store.activate(Some("scene-1".to_owned())).unwrap().unwrap();
    assert_eq!(active.active.as_deref(), Some("scene-1"));
    let deleted = store
        .edit(|list| {
            list.retain(|scene| scene.id != "scene-1");
            Ok(())
        })
        .unwrap()
        .unwrap();
    assert_eq!(deleted.active, None);
}
