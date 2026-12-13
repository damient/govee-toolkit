#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use serde_json::{Value, json};

use super::tests::{Bench, bench_with};

fn program(id: &str, room: &str, stage: bool) -> Value {
    let mut program =
        json!({ "id": id, "name": id, "room": room, "base": "base", "transition_ms": 0 });
    if stage {
        program["timed"] = json!([{ "scene": { "kind": "stage", "scene": "storm" }, "at_s": 0 }]);
    }
    program
}

/// `room-1` holds `AA:01` and `AA:02`, `room-2` holds `AA:02` and `BB:09`.
/// With `card`, `room-2` has an audio output of its own.
fn two_rooms(stage: bool, card: bool) -> Bench {
    let programs = json!([
        program("program-1", "room-1", stage),
        program("program-2", "room-2", stage)
    ]);
    let mut second = json!({ "id": "room-2", "name": "Kitchen", "devices": ["AA:02", "BB:09"] });
    if card {
        second["audio"] = json!("usb:card");
    }
    let rooms =
        json!([{ "id": "room-1", "name": "Living", "devices": ["AA:01", "AA:02"] }, second]);
    bench_with(&programs, &rooms)
}

#[tokio::test]
async fn two_rooms_run_a_program_each_and_the_later_start_takes_a_shared_light() {
    let b = two_rooms(false, false);
    b.autopilot.start("program-1").await.unwrap();
    b.autopilot.tick(&b.out).await;
    b.out.take();
    b.clock.add(1);
    b.autopilot.start("program-2").await.unwrap();
    b.autopilot.tick(&b.out).await;
    assert_eq!(
        b.out.take(),
        ["music base", "light AA:02 0", "light BB:09 0"]
    );
    let status = b.autopilot.status();
    assert_eq!(status.running.len(), 2, "the first program goes on");
    assert_eq!(status.running[0].lent, ["AA:02"]);
    b.autopilot.stop(Some("program-2")).await.unwrap();
    b.autopilot.tick(&b.out).await;
    assert_eq!(b.out.take(), ["light AA:02 0"], "the light comes back");
    assert_eq!(b.autopilot.status().running[0].lent, Vec::<String>::new());
}

#[tokio::test]
async fn a_start_in_a_room_stops_the_program_of_that_room_only() {
    let mut programs = json!([
        program("program-1", "room-1", false),
        program("program-2", "room-2", false)
    ]);
    programs
        .as_array_mut()
        .unwrap()
        .push(program("program-3", "room-1", false));
    let rooms = json!([{ "id": "room-1", "name": "Living", "devices": ["AA:01"] },
        { "id": "room-2", "name": "Kitchen", "devices": ["BB:09"] }]);
    let b = bench_with(&programs, &rooms);
    for id in ["program-1", "program-2", "program-3"] {
        b.autopilot.start(id).await.unwrap();
    }
    b.autopilot.tick(&b.out).await;
    let running: Vec<String> = b
        .autopilot
        .status()
        .running
        .into_iter()
        .map(|r| r.program)
        .collect();
    assert_eq!(running, ["program-2", "program-3"]);
}

#[tokio::test]
async fn on_one_audio_output_the_later_program_takes_the_player() {
    let b = two_rooms(true, false);
    b.autopilot.start("program-1").await.unwrap();
    b.autopilot.tick(&b.out).await;
    assert!(b.out.take()[0].starts_with("stage"));
    b.clock.add(1);
    b.autopilot.start("program-2").await.unwrap();
    b.autopilot.tick(&b.out).await;
    let sent = b.out.take();
    assert!(sent.contains(&"light AA:01 0".to_owned()), "{sent:?}");
    assert_eq!(
        sent.iter().filter(|s| s.starts_with("stage")).count(),
        1,
        "{sent:?}"
    );
    let status = b.autopilot.status();
    assert!(!status.running[0].player);
    assert!(status.running[1].player);
    assert_eq!(
        status.running[0].player_holder.as_deref(),
        Some("program-2")
    );
    assert_eq!(status.running[0].scene, None, "the base scene shows");
    assert_eq!(status.running[1].player_holder, None);
    assert!(status.running[1].scene.is_some());
    b.autopilot.stop(Some("program-2")).await.unwrap();
    b.autopilot.tick(&b.out).await;
    assert!(
        b.out.take().iter().any(|s| s.starts_with("stage")),
        "the first program takes the player back"
    );
    let first = &b.autopilot.status().running[0];
    assert!(first.player);
    assert_eq!(first.player_holder, None);
    assert!(first.scene.is_some(), "the Stage scene shows again");
}

#[tokio::test]
async fn with_an_audio_output_of_its_own_each_room_plays_its_show() {
    let b = two_rooms(true, true);
    b.autopilot.start("program-1").await.unwrap();
    b.autopilot.tick(&b.out).await;
    b.out.take();
    b.clock.add(1);
    b.autopilot.start("program-2").await.unwrap();
    b.autopilot.tick(&b.out).await;
    assert!(b.out.take()[0].starts_with("stage"));
    let status = b.autopilot.status();
    assert!(status.running.iter().all(|r| r.player));
    assert!(status.running.iter().all(|r| r.player_holder.is_none()));
    let holds = b.out.room_holds.lock().unwrap()["room-1"].clone();
    assert!(
        holds.0.contains_key(&govee_toolkit::DeviceId::new("AA:02")),
        "the shared light leaves the first show"
    );
}
