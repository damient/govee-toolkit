//! `DELETE /api/rooms/{id}` and `GET /api/rooms/{id}/links`.

#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

mod support;

use axum::Router;
use axum::http::StatusCode;
use serde_json::{Value, json};
use support::{app, call, folder, put_ok};

async fn post(app: &Router, uri: &str, body: &Value) -> Value {
    let (status, answer) = call(app, "POST", uri, &body.to_string()).await;
    assert!(status.is_success(), "{uri}: {answer}");
    answer
}

/// Two rooms, and for each one a layout, a Stage scene, a basic scene and a
/// program. A grid holds a pad of each scene and an action pad.
async fn two_rooms(app: &Router) {
    let rooms = json!({ "rooms": [
        { "name": "Living", "devices": ["AA:BB"] },
        { "name": "Den", "devices": ["AA:BB"] },
    ] });
    put_ok(app, "/api/rooms", &rooms.to_string()).await;
    let layout =
        json!({ "size": [4, 4, 3], "lights": [{ "device": "AA:BB", "position": [1, 1, 1] }] });
    for room in ["room-1", "room-2"] {
        put_ok(app, &format!("/api/stages/{room}"), &layout.to_string()).await;
    }
    for (name, room) in [("Glow", "room-1"), ("Calm", "room-2")] {
        let scene = json!({ "name": name, "room": room, "duration": 45 });
        post(app, "/api/library/scenes", &scene).await;
        let basic =
            json!({ "name": name, "room": room, "lights": [{ "device": "AA:BB", "on": true }] });
        post(app, "/api/basic-scenes", &basic).await;
        let program = json!({ "name": name, "room": room, "base": "scene-1" });
        post(app, "/api/autopilot/programs", &program).await;
    }
    let grid = json!({ "name": "Main", "columns": 3, "rows": 2, "pads": [
        { "at": 0, "kind": "stage", "scene": "glow" },
        { "at": 1, "kind": "basic", "scene": "scene-1" },
        { "at": 2, "kind": "stage", "scene": "calm" },
        { "at": 3, "kind": "basic", "scene": "scene-2" },
        { "at": 4, "kind": "action", "action": "off" },
    ] });
    post(app, "/api/pads/grids", &grid).await;
}

#[tokio::test]
async fn a_room_goes_with_what_names_it_and_its_lights_stay() {
    let dir = folder("room-delete");
    let app = app(&dir);
    two_rooms(&app).await;
    post(
        &app,
        "/api/autopilot/start",
        &json!({ "program": "program-1" }),
    )
    .await;
    post(&app, "/api/player/load", &json!({ "scene": "glow" })).await;

    let counts = json!({ "scenes": 1, "basic_scenes": 1, "programs": 1, "pads": 2 });
    let (status, links) = call(&app, "GET", "/api/rooms/room-1/links", "").await;
    assert_eq!((status, &links), (StatusCode::OK, &counts));
    let (status, answer) = call(&app, "DELETE", "/api/rooms/room-1", "").await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    assert_eq!(answer, json!({ "deleted": "room-1", "with": counts }));

    let (_, rooms) = call(&app, "GET", "/api/rooms", "").await;
    assert_eq!(
        rooms["rooms"],
        json!([{ "id": "room-2", "name": "Den", "devices": ["AA:BB"] }])
    );
    let (_, stages) = call(&app, "GET", "/api/stages", "").await;
    assert_eq!(stages["stages"].as_array().unwrap().len(), 1, "{stages}");
    assert_eq!(stages["stages"][0]["room"], "room-2");
    let (_, library) = call(&app, "GET", "/api/library", "").await;
    assert_eq!(library["scenes"].as_array().unwrap().len(), 1, "{library}");
    assert_eq!(library["scenes"][0]["id"], "calm");
    let (_, basic) = call(&app, "GET", "/api/basic-scenes", "").await;
    assert_eq!(basic["scenes"].as_array().unwrap().len(), 1, "{basic}");
    assert_eq!(basic["scenes"][0]["id"], "scene-2");
    let (_, pads) = call(&app, "GET", "/api/pads", "").await;
    let cells: Vec<&Value> = pads["grids"][0]["pads"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| &p["at"])
        .collect();
    assert_eq!(cells, [&json!(2), &json!(3), &json!(4)]);
    let (_, autopilot) = call(&app, "GET", "/api/autopilot", "").await;
    assert_eq!(
        autopilot["programs"].as_array().unwrap().len(),
        1,
        "{autopilot}"
    );
    assert_eq!(autopilot["programs"][0]["room"], "room-2");
    assert_eq!(autopilot["active"], Value::Null);
    let (_, player) = call(&app, "GET", "/api/player", "").await;
    assert_eq!(
        (&player["state"], &player["scene"]),
        (&json!("empty"), &Value::Null)
    );

    let (status, _) = call(&app, "DELETE", "/api/rooms/room-1", "").await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (status, _) = call(&app, "GET", "/api/rooms/room-1/links", "").await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[tokio::test]
async fn a_delete_leaves_the_player_with_a_scene_of_another_room() {
    let dir = folder("room-delete-player");
    let app = app(&dir);
    two_rooms(&app).await;
    post(&app, "/api/player/load", &json!({ "scene": "calm" })).await;
    let (status, _) = call(&app, "DELETE", "/api/rooms/room-1", "").await;
    assert_eq!(status, StatusCode::OK);
    let (_, player) = call(&app, "GET", "/api/player", "").await;
    assert_eq!(
        (&player["state"], &player["scene"]),
        (&json!("stopped"), &json!("calm"))
    );
    std::fs::remove_dir_all(&dir).unwrap();
}
