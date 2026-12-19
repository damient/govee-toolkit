#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use axum::http::StatusCode;
use serde_json::{Value, json};

use super::*;
use crate::store::{slot, valid};

fn list(values: Value) -> Result<Vec<Grid>, String> {
    valid(serde_json::from_value(values).map_err(|e| e.to_string())?)
}

fn grid(pads: &Value) -> Value {
    json!([{ "name": "Friday", "columns": 4, "rows": 2, "pads": pads }])
}

#[test]
fn a_grid_holds_pads_of_each_kind() {
    let pads = json!([
        { "at": 5, "kind": "track", "track": "rain" },
        { "at": 0, "kind": "basic", "scene": "scene-1" },
        { "at": 1, "kind": "stage", "track": "rain", "scene": "drop" },
        { "at": 2, "kind": "stage", "scene": "loop" },
        { "at": 3, "kind": "action", "action": "stop" },
    ]);
    let grids = list(grid(&pads)).unwrap();
    assert_eq!(grids[0].id, "grid-1");
    let cells: Vec<u16> = grids[0].pads.iter().map(|pad| pad.at).collect();
    assert_eq!(cells, [0, 1, 2, 3, 5]);
    // Studio reads a missing key, not `null`, for a Stage scene with no track.
    let written = serde_json::to_value(&grids[0].pads[2]).unwrap();
    assert!(written.get("track").is_none());
}

#[test]
fn a_grid_refuses_a_pad_that_does_not_fit() {
    let one = |pad: Value| list(grid(&json!([pad])));
    assert!(one(json!({ "at": 8, "kind": "track", "track": "rain" })).is_err());
    assert!(one(json!({ "at": 0, "kind": "track", "track": "../x" })).is_err());
    assert!(one(json!({ "at": 0, "kind": "track", "track": "a", "scene": "b" })).is_err());
    assert!(one(json!({ "at": 0, "kind": "basic", "track": "a" })).is_err());
    assert!(one(json!({ "at": 0, "kind": "stage", "track": "a" })).is_err());
    assert!(one(json!({ "at": 0, "kind": "stage", "scene": "Drop" })).is_err());
    assert!(one(json!({ "at": 0, "kind": "flash" })).is_err());
    assert!(one(json!({ "at": 0, "kind": "action" })).is_err());
    assert!(one(json!({ "at": 0, "kind": "action", "action": "flash" })).is_err());
    assert!(one(json!({ "at": 0, "kind": "action", "action": "on", "track": "a" })).is_err());
    assert!(one(json!({ "at": 0, "kind": "track", "track": "a", "action": "on" })).is_err());
    let twice = json!([
        { "at": 1, "kind": "track", "track": "a" },
        { "at": 1, "kind": "track", "track": "b" },
    ]);
    assert!(list(grid(&twice)).is_err());
    assert!(list(json!([{ "name": "A", "columns": 9, "rows": 1 }])).is_err());
    assert!(list(json!([{ "name": "A", "columns": 1, "rows": 0 }])).is_err());
    assert!(list(json!([{ "name": " ", "columns": 1, "rows": 1 }])).is_err());
}

#[test]
fn an_edit_changes_one_grid_of_the_server() {
    let store = Store::default();
    let add = |name: &str| {
        let grid: Grid =
            serde_json::from_value(json!({ "name": name, "columns": 4, "rows": 3 })).unwrap();
        store.edit(move |list| {
            list.push(grid);
            Ok(())
        })
    };
    add("A").unwrap();
    add("B").unwrap();
    assert_eq!(add(" ").unwrap_err().0, StatusCode::BAD_REQUEST);
    let pads = store
        .edit(|list| {
            slot(list, "grid-1")?;
            list.retain(|grid| grid.id != "grid-1");
            Ok(())
        })
        .unwrap()
        .unwrap();
    assert_eq!(pads.grids[0].name, "B");
    assert_eq!(add("C").unwrap().unwrap().grids[1].id, "grid-3");
    let missing = store.edit(|list| slot(list, "grid-1").map(|_| ()));
    assert_eq!(missing.unwrap_err().0, StatusCode::NOT_FOUND);
}

#[test]
fn the_live_json_of_an_older_server_moves_to_pads_json() {
    let dir = std::env::temp_dir().join(format!("govee-pads-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let grids = json!({ "version": VERSION,
        "grids": [{ "id": "grid-1", "name": "A", "columns": 1, "rows": 1 }] });
    std::fs::write(dir.join("live.json"), grids.to_string()).unwrap();
    let storage = Storage::in_dir(&dir);
    assert_eq!(open(Some(&storage)).unwrap().get().grids[0].name, "A");
    assert!(!dir.join("live.json").exists());
    std::fs::write(dir.join("live.json"), "{}").unwrap();
    assert_eq!(open(Some(&storage)).unwrap().get().grids.len(), 1);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_grid_keeps_its_room_until_the_room_goes() {
    let values = json!([{ "name": "Bar", "room": "room-2", "columns": 2, "rows": 2 }]);
    let mut grids = list(values).unwrap();
    assert_eq!(grids[0].room.as_deref(), Some("room-2"));
    unlink(&mut grids, &Gone::default(), "room-1");
    assert_eq!(grids[0].room.as_deref(), Some("room-2"));
    unlink(&mut grids, &Gone::default(), "room-2");
    assert!(
        serde_json::to_value(&grids[0])
            .unwrap()
            .get("room")
            .is_none()
    );
    let bad = json!([{ "name": "Bar", "room": "../x", "columns": 2, "rows": 2 }]);
    assert!(list(bad).is_err());
}
