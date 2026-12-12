//! A scene that the page plays while the program runs: the program shows it
//! and keeps running, also for a scene that the saved program does not play.

#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use super::Clock;
use super::engine::State;
use super::model::Scene;
use super::tests::{bench, evening};

#[tokio::test]
async fn the_page_can_play_a_basic_scene_out_of_the_program_for_a_length() {
    let b = bench(&evening());
    b.autopilot.start("program-1").await.unwrap();
    b.autopilot.tick(&b.out).await;
    b.out.take();
    let other = Scene::Basic {
        scene: "other".to_owned(),
    };
    assert!(
        b.autopilot
            .force(None, Some(other.clone()), Some(0))
            .is_err()
    );
    b.autopilot.force(None, Some(other), Some(120)).unwrap();
    b.autopilot.tick(&b.out).await;
    assert_eq!(b.out.take()[0], "music other");
    let status = b.autopilot.running();
    assert_eq!(b.autopilot.status().state, State::Running);
    assert!(status.forced);
}

#[tokio::test]
async fn a_stage_scene_out_of_the_program_plays_for_the_length_of_the_library() {
    let b = bench(&evening());
    b.autopilot.start("program-1").await.unwrap();
    b.autopilot.tick(&b.out).await;
    b.out.take();
    let storm = Scene::Stage {
        track: None,
        scene: "storm".to_owned(),
    };
    b.autopilot.force(None, Some(storm.clone()), None).unwrap();
    b.autopilot.tick(&b.out).await;
    assert_eq!(b.out.take(), [format!("stage {storm:?} 0")]);
    let status = b.autopilot.running();
    assert_eq!(b.autopilot.status().state, State::Running);
    assert!(status.forced);
    let now = b.clock.now().timestamp().as_second();
    assert_eq!(status.ends, Some(now + 90));
}
