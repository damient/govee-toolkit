//! `/api/stages`.

#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

mod support;

use axum::http::StatusCode;
use serde_json::json;
use support::{app, call, folder};

fn layout() -> serde_json::Value {
    json!({
        "size": [4, 3.5, 2.5],
        "objects": [{ "id": "sofa-1", "label": "sofa", "color": "#6f7a8c",
            "position": [0.95, 1.3, 0], "size": [2, 0.9, 0.85] }],
        "lights": [
            { "device": "1C:8B:C4:A2:C0:46:64:6E", "position": [2.8, 2.2, 0.85],
              "up": [0, 0, 1], "facing": [0, 1, 0] },
            { "device": "D4:AD:D4:AD:FC:7F:6B:AF", "path": [[1.5, 3.5, 0], [1.5, 3.25, 0]] }
        ]
    })
}

#[tokio::test]
async fn a_layout_survives_a_restart_and_leaves_with_its_room() {
    let dir = folder("stages-room");
    let rooms = json!({ "rooms": [{ "name": "Living" }, { "name": "Desk" }] }).to_string();
    call(&app(&dir), "PUT", "/api/rooms", &rooms).await;

    let (status, saved) = call(
        &app(&dir),
        "PUT",
        "/api/stages/room-1",
        &layout().to_string(),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{saved}");
    assert_eq!(saved["stages"][0]["room"], "room-1");
    let (_, read) = call(&app(&dir), "GET", "/api/stages", "").await;
    assert_eq!(read, saved);
    assert_eq!(
        read["stages"][0]["lights"][1]["path"][1],
        json!([1.5, 3.25, 0.0])
    );

    let rooms = json!({ "rooms": [{ "id": "room-2", "name": "Desk" }] }).to_string();
    call(&app(&dir), "PUT", "/api/rooms", &rooms).await;
    let (_, read) = call(&app(&dir), "GET", "/api/stages", "").await;
    assert_eq!(read, json!({ "stages": [] }));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[tokio::test]
async fn a_layout_needs_its_room_and_a_valid_shape() {
    let dir = folder("stages-invalid");
    let app = app(&dir);
    let body = layout().to_string();
    let (status, _) = call(&app, "PUT", "/api/stages/room-1", &body).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    call(&app, "PUT", "/api/rooms", r#"{"rooms":[{"name":"A"}]}"#).await;

    let mut neither = layout();
    neither["lights"][1]["path"] = json!(null);
    let (status, _) = call(&app, "PUT", "/api/stages/room-1", &neither.to_string()).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let mut other = layout();
    other["room"] = json!("room-9");
    let (status, _) = call(&app, "PUT", "/api/stages/room-1", &other.to_string()).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(!dir.join("stages.json").exists());

    call(&app, "PUT", "/api/stages/room-1", &body).await;
    let (status, read) = call(&app, "DELETE", "/api/stages/room-1", "").await;
    assert_eq!((status, read), (StatusCode::OK, json!({ "stages": [] })));
    let (status, _) = call(&app, "DELETE", "/api/stages/room-1", "").await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[tokio::test]
async fn the_pixels_of_a_room_follow_its_layout() {
    let dir = folder("stages-pixels");
    let app = app(&dir);
    let (status, _) = call(&app, "GET", "/api/stages/room-1/pixels", "").await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let rooms = json!({ "rooms": [{ "name": "A", "devices": ["AA", "BB"] }] }).to_string();
    call(&app, "PUT", "/api/rooms", &rooms).await;
    let layout =
        json!({ "size": [4, 4, 3], "lights": [{ "device": "AA", "position": [1, 1, 1] }] });
    call(&app, "PUT", "/api/stages/room-1", &layout.to_string()).await;
    let (status, body) = call(&app, "GET", "/api/stages/room-1/pixels", "").await;
    assert_eq!(status, StatusCode::OK, "{body}");
    // AA has no SKU in config.yaml: one pixel. BB has no placement: none.
    assert_eq!(body["pixels"].as_array().unwrap().len(), 1);
    assert_eq!(body["pixels"][0]["light"], "AA");
    std::fs::remove_dir_all(&dir).unwrap();
}
