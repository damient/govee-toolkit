//! What users hold while a program runs: the program goes on around it,
//! and a release gives it back.

#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use govee_toolkit::DeviceId;
use serde_json::{Value, json};

use super::hands::{Hands, Part, Taking};
use super::model::Scene;
use super::tests::{bench, evening};
use crate::player::Hold;

fn applied(client: &str, ids: &[&str], change: &Value) -> String {
    let mut event = change.clone();
    event["v"] = json!(1);
    event["kind"] = json!("applied");
    event["client"] = json!(client);
    event["ids"] = json!(ids);
    event.to_string()
}

fn sent_to(b: &super::tests::Bench) -> Vec<(String, Value)> {
    std::mem::take(&mut *b.out.changes.lock().unwrap())
}

async fn running() -> super::tests::Bench {
    let b = bench(&evening());
    b.autopilot.start("program-1").await.unwrap();
    b.autopilot.tick(&b.out).await;
    b.out.take();
    sent_to(&b);
    b
}

#[tokio::test]
async fn the_program_goes_on_around_a_light_that_a_user_took() {
    let b = running().await;
    b.autopilot.heard(&applied(
        "tab-1",
        &["AA:02"],
        &json!({ "color": "#ffffff" }),
    ));
    b.autopilot.tick(&b.out).await;
    b.clock.add(600);
    b.autopilot.tick(&b.out).await;
    let sent = sent_to(&b);
    assert_eq!(sent.len(), 2);
    assert_eq!(sent[0].1["color"], "#ff0000");
    assert_eq!(
        sent[1],
        (
            "AA:02".to_owned(),
            json!({ "power": true, "brightness": 80 })
        ),
        "the light keeps its look, and the program keeps its brightness"
    );
}

#[tokio::test]
async fn a_remote_action_takes_what_it_changes_and_nothing_else() {
    let b = running().await;
    b.autopilot
        .heard(&applied("remote", &["AA:01"], &json!({ "brightness": 20 })));
    b.autopilot.tick(&b.out).await;
    assert_eq!(b.autopilot.status().state, super::engine::State::Running);
    b.clock.add(600);
    b.autopilot.tick(&b.out).await;
    let sent = sent_to(&b);
    assert_eq!(sent[0].1, json!({ "power": true, "color": "#ff0000" }));
    assert_eq!(sent[1].1["brightness"], 80);
}

#[tokio::test]
async fn a_light_that_a_user_switched_off_gets_nothing_until_a_release() {
    let b = running().await;
    b.autopilot
        .heard(&applied("tab-1", &["AA:01"], &json!({ "power": false })));
    b.autopilot.tick(&b.out).await;
    b.clock.add(600);
    b.autopilot.tick(&b.out).await;
    let sent = sent_to(&b);
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].0, "AA:02");
    let id = b.autopilot.running().takeovers[0].id.clone();
    b.autopilot.give_back(None, Some(&id)).unwrap();
    b.autopilot.tick(&b.out).await;
    let sent = sent_to(&b);
    assert_eq!(
        sent.len(),
        1,
        "the release sends to the light that came back"
    );
    assert_eq!(sent[0].0, "AA:01");
    assert_eq!(b.autopilot.running().takeovers.len(), 0);
}

#[tokio::test]
async fn the_room_level_scales_each_brightness_of_the_program() {
    let b = running().await;
    b.autopilot.set_level(None, 50).unwrap();
    b.autopilot.tick(&b.out).await;
    let sent = sent_to(&b);
    assert_eq!(sent.len(), 2);
    assert!(sent.iter().all(|(_, change)| change["brightness"] == 40));
    assert_eq!(b.autopilot.running().level, 50);
    assert!(b.autopilot.set_level(None, 0).is_err());
}

#[tokio::test]
async fn a_show_that_a_user_loads_takes_the_player_until_it_ends() {
    let b = running().await;
    *b.out.loaded.lock().unwrap() = Some(("room-1".to_owned(), "party".to_owned()));
    b.autopilot
        .touched_player(Some("tab-1"), "/api/player/load", None);
    *b.out.playing.lock().unwrap() = true;
    b.autopilot.tick(&b.out).await;
    let status = b.autopilot.running();
    assert!(!status.player);
    assert_eq!(status.takeovers[0].origin.as_deref(), Some("stage:party"));
    assert_eq!(
        b.out.take(),
        Vec::<String>::new(),
        "the show drives the room"
    );
    b.autopilot.stop(None).await.unwrap();
    b.autopilot.tick(&b.out).await;
    assert_eq!(
        b.out.take(),
        Vec::<String>::new(),
        "a stop leaves the show of the user"
    );
}

#[tokio::test]
async fn the_program_gets_the_player_back_when_the_show_of_a_user_ends() {
    let b = running().await;
    *b.out.loaded.lock().unwrap() = Some(("room-1".to_owned(), "party".to_owned()));
    b.autopilot
        .touched_player(Some("tab-1"), "/api/player/load", None);
    b.autopilot.tick(&b.out).await;
    b.out.take();
    b.clock.add(10);
    b.autopilot.tick(&b.out).await;
    assert!(b.autopilot.running().player);
    assert_eq!(b.out.take()[0], "music base");
}

#[tokio::test]
async fn the_player_event_that_tells_the_end_of_the_show_gives_the_player_back() {
    let b = running().await;
    *b.out.loaded.lock().unwrap() = Some(("room-1".to_owned(), "party".to_owned()));
    *b.out.playing.lock().unwrap() = true;
    b.autopilot
        .touched_player(Some("tab-1"), "/api/player/load", None);
    b.autopilot.tick(&b.out).await;
    b.clock.add(10);
    *b.out.playing.lock().unwrap() = false;
    b.autopilot.tick(&b.out).await;
    assert!(!b.autopilot.running().player, "no event told the end yet");
    let event = |device: Value| {
        json!({ "v": 1, "kind": "player", "client": null, "state": "stopped", "device": device })
            .to_string()
    };
    b.autopilot.heard(&event(json!("other-output")));
    b.autopilot.tick(&b.out).await;
    assert!(!b.autopilot.running().player, "another player stopped");
    b.autopilot.heard(&event(Value::Null));
    b.out.take();
    b.autopilot.tick(&b.out).await;
    assert!(b.autopilot.running().player);
    assert_eq!(b.out.take()[0], "music base");
}

#[tokio::test]
async fn a_light_that_a_user_took_leaves_the_stage_scene_of_the_program() {
    let mut program = evening();
    program["timed"] = json!([{ "scene": { "kind": "stage", "scene": "storm" }, "at_s": 0 }]);
    let b = bench(&program);
    b.autopilot.start("program-1").await.unwrap();
    b.autopilot.tick(&b.out).await;
    assert!(b.out.take()[0].starts_with("stage"));
    b.autopilot.heard(&applied(
        "tab-1",
        &["AA:02"],
        &json!({ "color": "#ffffff" }),
    ));
    b.autopilot
        .heard(&applied("tab-1", &["AA:01"], &json!({ "brightness": 10 })));
    b.autopilot.tick(&b.out).await;
    let (holds, level) = b.out.holds.lock().unwrap().clone().unwrap();
    assert_eq!(holds.get(&DeviceId::new("AA:02")), Some(&Hold::Out));
    assert_eq!(holds.get(&DeviceId::new("AA:01")), Some(&Hold::Level));
    assert_eq!(level, 100);
    assert_eq!(b.out.take(), Vec::<String>::new(), "the show goes on");
    b.autopilot.stop(None).await.unwrap();
    b.autopilot.tick(&b.out).await;
    assert!(b.out.holds.lock().unwrap().is_none());
}

#[tokio::test]
async fn a_basic_scene_on_some_lights_leaves_the_stage_scene_on_the_others() {
    let mut program = evening();
    program["timed"] = json!([{ "scene": { "kind": "stage", "scene": "storm" }, "at_s": 0 }]);
    let b = bench(&program);
    b.autopilot.start("program-1").await.unwrap();
    b.autopilot.tick(&b.out).await;
    b.out.take();
    let change = json!({ "power": true, "color": "#00ff00", "origin": "basic:bar" });
    b.autopilot.heard(&applied("remote", &["AA:01"], &change));
    b.autopilot.tick(&b.out).await;
    let status = b.autopilot.running();
    assert!(status.player);
    assert_eq!(
        status.scene,
        Some(Scene::Stage {
            track: None,
            scene: "storm".to_owned()
        })
    );
    assert_eq!(status.takeovers[0].origin.as_deref(), Some("basic:bar"));
}

fn taking(client: &str, lights: &[&str], parts: &[Part], at: i64) -> Taking {
    Taking {
        client: Some(client.to_owned()),
        origin: None,
        change: serde_json::Map::new(),
        lights: lights.iter().map(DeviceId::new).collect(),
        parts: parts.iter().copied().collect(),
        player: None,
        at,
    }
}

#[test]
fn the_last_change_takes_a_part_and_a_release_gives_it_to_the_program() {
    let mut hands = Hands::default();
    hands.take(taking("tab-1", &["AA:01", "AA:02"], &[Part::Look], 1));
    hands.take(taking("remote", &["AA:02"], &[Part::Look, Part::Power], 2));
    assert_eq!(hands.list().len(), 2);
    let remote = hands.list()[1].id.clone();
    hands.release(&remote).unwrap();
    let change = json!({ "power": true, "color": "#ff0000" });
    assert_eq!(
        hands.mine("AA:02", change.clone()),
        Some(change),
        "the light goes back to the program, not to the older change"
    );
    assert_eq!(hands.mine("AA:01", json!({ "color": "#ff0000" })), None);
}

#[test]
fn the_steps_of_a_slider_make_one_takeover() {
    let mut hands = Hands::default();
    for at in 0..5 {
        hands.take(taking("tab-1", &["AA:01"], &[Part::Brightness], at));
    }
    assert_eq!(hands.list().len(), 1);
    hands.take(taking("tab-1", &["AA:01", "AA:02"], &[Part::Brightness], 6));
    assert_eq!(
        hands.list().len(),
        1,
        "the new change took every part of the old one"
    );
}
