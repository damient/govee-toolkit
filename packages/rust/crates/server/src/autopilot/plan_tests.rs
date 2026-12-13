#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use serde_json::json;

use super::model::{Program, Scene};
use super::plan::{at, round};

fn program(random: &serde_json::Value, timed: &serde_json::Value) -> Program {
    serde_json::from_value(json!({
        "id": "program-1", "name": "Evening", "room": "room-1", "base": "base",
        "random": random, "timed": timed,
    }))
    .unwrap()
}

fn basic(id: &str) -> Scene {
    Scene::Basic {
        scene: id.to_owned(),
    }
}

fn stage(id: &str) -> Scene {
    Scene::Stage {
        track: None,
        scene: id.to_owned(),
    }
}

const fn none(_: &Scene) -> Option<u32> {
    None
}

#[test]
fn a_program_with_no_other_scene_shows_its_base() {
    let program = program(&json!([]), &json!([]));
    let slot = at(&program, &none, 7, 5000);
    assert_eq!(slot.scene, None);
    assert_eq!(round(&program, &none), 86_400);
}

#[test]
fn a_timed_scene_plays_at_its_time_and_the_timeline_starts_again() {
    let timed = json!([{ "scene": { "kind": "basic", "scene": "night" }, "at_s": 7200, "duration_s": 600 }]);
    let program = program(&json!([]), &timed);
    assert_eq!(round(&program, &none), 7800);
    assert_eq!(at(&program, &none, 1, 7199).scene, None);
    let slot = at(&program, &none, 1, 7300);
    assert_eq!(
        (slot.scene, slot.from, slot.until),
        (Some(basic("night")), 7200, 7800)
    );
    let again = at(&program, &none, 1, 7800 + 7300);
    assert_eq!(
        (again.scene, again.from),
        (Some(basic("night")), 7800 + 7200)
    );
    assert_eq!(at(&program, &none, 1, 7800 + 10).scene, None);
}

#[test]
fn a_timed_scene_that_starts_cuts_the_one_before() {
    let timed = json!([
        { "scene": { "kind": "basic", "scene": "a" }, "at_s": 0, "duration_s": 600 },
        { "scene": { "kind": "basic", "scene": "b" }, "at_s": 300, "duration_s": 60 },
    ]);
    let program = program(&json!([]), &timed);
    assert_eq!(at(&program, &none, 1, 100).until, 300);
    assert_eq!(at(&program, &none, 1, 310).scene, Some(basic("b")));
}

fn randoms() -> serde_json::Value {
    json!([
        { "scene": { "kind": "basic", "scene": "a" }, "min_s": 60, "max_s": 120, "duration_s": 30, "weight": 1 },
        { "scene": { "kind": "basic", "scene": "b" }, "min_s": 60, "max_s": 120, "duration_s": 30, "weight": 1 },
    ])
}

/// The scenes of the random slots in the first `seconds`, in order.
fn plays(program: &Program, seed: u64, seconds: i64) -> Vec<(Scene, i64, i64)> {
    let mut list: Vec<(Scene, i64, i64)> = Vec::new();
    for second in 0..seconds {
        let slot = at(program, &none, seed, second);
        if let Some(scene) = slot.scene
            && list.last().is_none_or(|last| last.1 != slot.from)
        {
            list.push((scene, slot.from, slot.until));
        }
    }
    list
}

#[test]
fn the_same_seed_gives_the_same_timeline() {
    let program = program(&randoms(), &json!([]));
    assert_eq!(plays(&program, 42, 3600), plays(&program, 42, 3600));
    assert_ne!(plays(&program, 42, 3600), plays(&program, 43, 3600));
}

#[test]
fn a_random_scene_never_plays_twice_in_a_row_and_keeps_its_gap() {
    let program = program(&randoms(), &json!([]));
    let list = plays(&program, 9, 4 * 3600);
    assert!(list.len() > 20, "{}", list.len());
    for pair in list.windows(2) {
        assert_ne!(pair[0].0, pair[1].0);
        assert!(pair[1].1 >= pair[0].2);
    }
    for (scene, from, until) in &list {
        assert_eq!(until - from, 30);
        let earlier = list
            .iter()
            .filter(|p| p.0 == *scene && p.2 <= *from)
            .map(|p| p.2)
            .max();
        assert!(
            earlier.is_none_or(|end| from - end >= 60),
            "{scene:?} at {from}"
        );
    }
}

#[test]
fn a_heavier_scene_plays_more_often() {
    let mut random = randoms();
    random[0]["weight"] = json!(100);
    random[0]["min_s"] = json!(60);
    random[1]["min_s"] = json!(60);
    let program = program(&random, &json!([]));
    let list = plays(&program, 3, 6 * 3600);
    let heavy = list.iter().filter(|p| p.0 == basic("a")).count();
    assert!(heavy * 2 >= list.len(), "{heavy} of {}", list.len());
}

#[test]
fn a_timed_scene_wins_over_a_random_scene() {
    let random = json!([{ "scene": { "kind": "basic", "scene": "r" }, "min_s": 60, "max_s": 60, "duration_s": 120, "weight": 1 }]);
    let timed =
        json!([{ "scene": { "kind": "basic", "scene": "t" }, "at_s": 100, "duration_s": 50 }]);
    let program = program(&random, &timed);
    let slot = at(&program, &none, 1, 70);
    assert_eq!((slot.scene, slot.until), (Some(basic("r")), 100));
    assert_eq!(at(&program, &none, 1, 120).scene, Some(basic("t")));
}

#[test]
fn a_stage_scene_plays_for_its_length_and_one_with_no_length_is_skipped() {
    let random = json!([{ "scene": { "kind": "stage", "scene": "storm" }, "min_s": 60, "max_s": 60, "weight": 1 }]);
    let program = program(&random, &json!([]));
    assert_eq!(at(&program, &none, 1, 70).scene, None);
    let length = |scene: &Scene| (*scene == stage("storm")).then_some(45);
    let slot = at(&program, &length, 1, 70);
    assert_eq!(
        (slot.scene, slot.from, slot.until),
        (Some(stage("storm")), 60, 105)
    );
}

#[test]
fn a_single_random_scene_plays_again_after_its_gap() {
    let random = json!([{ "scene": { "kind": "basic", "scene": "r" }, "min_s": 60, "max_s": 60, "duration_s": 10, "weight": 1 }]);
    let program = program(&random, &json!([]));
    let list = plays(&program, 1, 300);
    let starts: Vec<i64> = list.iter().map(|p| p.1).collect();
    assert_eq!(starts, [60, 130, 200, 270]);
}
