#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use axum::http::StatusCode;
use serde_json::json;

use crate::inproc::{Api, Refused, at};
use crate::{Options, Web};

fn api() -> Api {
    let options = Options {
        web: Web::None,
        ..Options::default()
    };
    Api {
        app: crate::router(&options).unwrap(),
        client: "tab-1".into(),
        origin: None,
    }
}

#[tokio::test]
async fn a_press_marks_the_scene_and_answers_each_light() {
    let api = api();
    let missing = api.post("/basic-scenes/scene-9/play", json!({})).await;
    assert!(matches!(missing, Err(Refused(StatusCode::NOT_FOUND, _))));
    let light = |device: &str| json!({ "device": device, "on": true, "color": "#ff0000" });
    let scene = json!({ "name": "Red", "lights": [light("AA:BB:CC:DD:EE:01"), light("AA:BB:CC:DD:EE:02")] });
    api.post("/basic-scenes", scene).await.unwrap();
    let answer = api
        .post("/basic-scenes/scene-1/play", json!({ "transition": false }))
        .await
        .unwrap();
    assert!(at(&answer, "player").is_object(), "{answer}");
    let devices = at(&answer, "devices").as_array().unwrap();
    assert_eq!(devices.len(), 2, "one request for the two lights: {answer}");
    assert!(
        devices.iter().all(|one| one["ok"] == false),
        "no light is known"
    );
    let list = api.get("/basic-scenes").await.unwrap();
    assert_eq!(list["active"], "scene-1");
}
