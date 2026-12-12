//! A stop from the page: what the engine stops, and the status that it
//! answers before the next tick.

#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use serde_json::json;

use super::engine::State;
use super::model::Scene;
use super::tests::{bench, evening};

#[tokio::test]
async fn a_stop_from_the_page_stops_a_stage_scene_that_the_program_plays() {
    let mut program = evening();
    program["timed"] = json!([{ "scene": { "kind": "stage", "scene": "storm" }, "at_s": 0 }]);
    let b = bench(&program);
    b.autopilot.start("program-1").await.unwrap();
    b.autopilot.tick(&b.out).await;
    assert!(b.out.take()[0].starts_with("stage"));
    b.autopilot.stop(None).await.unwrap();
    b.autopilot.tick(&b.out).await;
    assert_eq!(b.out.take(), ["stop"]);
}

#[tokio::test]
async fn a_stop_from_the_page_stops_the_track_of_a_basic_scene_that_the_program_plays() {
    let mut program = evening();
    program["base"] = json!("song");
    let b = bench(&program);
    b.autopilot.start("program-1").await.unwrap();
    b.autopilot.tick(&b.out).await;
    assert_eq!(b.out.take()[0], "music song");
    b.autopilot.stop(None).await.unwrap();
    assert_eq!(
        b.autopilot.status().state,
        State::Idle,
        "before the next tick"
    );
    b.autopilot.tick(&b.out).await;
    assert_eq!(b.out.take(), ["stop"]);
}

#[tokio::test]
async fn a_stop_stops_the_track_that_a_scene_with_no_track_left_playing() {
    let mut program = evening();
    program["base"] = json!("song");
    let b = bench(&program);
    b.autopilot.start("program-1").await.unwrap();
    b.autopilot.tick(&b.out).await;
    let night = Scene::Basic {
        scene: "night".to_owned(),
    };
    b.autopilot.force(None, Some(night), None).unwrap();
    b.autopilot.tick(&b.out).await;
    assert_eq!(b.out.take().last().unwrap(), "light AA:02 800");
    b.autopilot.stop(None).await.unwrap();
    b.autopilot.tick(&b.out).await;
    assert_eq!(b.out.take(), ["stop"]);
}
