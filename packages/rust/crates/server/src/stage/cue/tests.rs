#![allow(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::needless_pass_by_value
)]

use serde_json::{Value, json};

use super::{Cue, Cues, LightState, paint};
use crate::stage::Scene;

const A: &str = "AA";
const B: &str = "BB";

fn state_at(cues: &[Cue], light: &str, t: f64) -> LightState {
    Cues::new(cues).state_at(light, t)
}

fn due(cues: &[Cue], light: &str, lead: f64, from: f64, to: f64) -> Vec<String> {
    let cues = Cues::new(cues);
    cues.due(light, lead, from, to)
        .map(|c| c.id.clone())
        .collect()
}

fn scene(extra: Value) -> Result<Scene, String> {
    let mut base = json!({ "version": 1, "name": "s", "room": "r", "mode": "cues",
        "duration": 60 });
    if let (Some(base), Some(extra)) = (base.as_object_mut(), extra.as_object()) {
        base.extend(extra.clone());
    }
    let scene: Scene = serde_json::from_value(base).map_err(|e| e.to_string())?;
    scene.check().map_err(|e| e.to_string())?;
    Ok(scene)
}

fn cues() -> Scene {
    scene(json!({ "cues": [
        { "id": "c3", "at": 20, "only": [A], "set": { "scene": "Aurora", "hue": 30 } },
        { "id": "c1", "at": 0, "set": { "power": true, "brightness": 60, "color": "#ff8800" } },
        { "id": "c2", "at": 10, "only": [B], "set": { "brightness": 20, "gradient": true } },
        { "id": "c4", "at": 20, "set": { "color_temp": 2700 } },
    ] }))
    .unwrap()
}

#[test]
fn a_group_holds_the_value_of_the_last_cue_that_set_it() {
    let s = cues();
    assert_eq!(state_at(&s.cues, A, -1.0), LightState::default());
    let a = state_at(&s.cues, A, 15.0);
    assert_eq!(
        (a.power, a.brightness, a.gradient),
        (Some(true), Some(60), None)
    );
    assert_eq!(a.look.unwrap().color.unwrap().rgb(), [255, 136, 0]);
    let b = state_at(&s.cues, B, 15.0);
    assert_eq!((b.brightness, b.gradient), (Some(20), Some(true)));
    assert!(b.look.unwrap().color.is_some());
}

#[test]
fn two_cues_at_one_time_apply_in_the_order_of_the_list() {
    let s = cues();
    let a = state_at(&s.cues, A, 20.0);
    let look = a.look.unwrap();
    assert_eq!((look.color_temp, look.scene), (Some(2700), None));
    assert_eq!(a.brightness, Some(60));
    let set = state_at(&s.cues, B, 30.0).set();
    assert_eq!(
        (set.power, set.brightness, set.gradient),
        (Some(true), Some(20), Some(true))
    );
    assert_eq!(set.color_temp, Some(2700));
}

#[test]
fn a_cue_is_due_once_its_lead_crossed_the_clock() {
    let s = cues();
    assert_eq!(due(&s.cues, A, 0.0, 0.0, 19.9), Vec::<String>::new());
    assert_eq!(due(&s.cues, A, 0.5, 19.0, 19.5), ["c3", "c4"]);
    assert_eq!(due(&s.cues, B, 0.0, 9.0, 20.0), ["c2", "c4"]);
    assert_eq!(due(&s.cues, A, 0.0, -1.0, 0.0), ["c1"]);
}

#[test]
fn the_preview_paints_the_state() {
    let s = cues();
    let a = state_at(&s.cues, A, 5.0);
    assert_eq!(paint(&a, 2, None, None), [[153, 81, 0], [153, 81, 0]]);
    let scene = state_at(&s.cues, A, 20.0);
    assert_eq!(paint(&scene, 1, None, None)[0], [153, 99, 51]);
    let off = LightState {
        power: Some(false),
        ..LightState::default()
    };
    assert_eq!(paint(&off, 1, None, None), [[0, 0, 0]]);
    assert_eq!(paint(&LightState::default(), 1, None, None), [[96, 96, 96]]);
    let zones = scene_with(json!({ "segment": { "zones": [1], "color": "#0000ff" } }));
    assert_eq!(
        paint(&zones, 4, Some(2), None),
        [[96; 3], [96; 3], [0, 0, 255], [0, 0, 255]]
    );
    let drawn = scene_with(json!({ "draw": ["#ff0000", "#00ff00"] }));
    assert_eq!(paint(&drawn, 4, None, None)[3], [0, 255, 0]);
    let played = scene_with(json!({ "scene": "Aurora" }));
    assert_eq!(paint(&played, 1, None, None), [[96; 3]]);
    let palette = [[255, 0, 0], [0, 0, 255]];
    assert_eq!(
        paint(&played, 4, None, Some(&palette)),
        [[255, 0, 0], [255, 0, 0], [0, 0, 255], [0, 0, 255]]
    );
}

fn scene_with(set: Value) -> LightState {
    let s = scene(json!({ "cues": [{ "id": "c", "at": 0, "set": set }] })).unwrap();
    state_at(&s.cues, A, 0.0)
}

#[test]
fn the_check_refuses_what_the_mode_does_not_take() {
    let refused = |extra: Value| scene(extra).unwrap_err();
    assert!(refused(json!({ "layers": [{ "id": "l" }] })).starts_with("layers"));
    assert!(refused(json!({ "palettes": [{ "stops": ["#ffffff"] }] })).starts_with("palettes"));
    assert!(refused(json!({ "master": {} })).starts_with("master"));
    assert!(refused(json!({ "bulbs": {} })).starts_with("bulbs"));
    assert!(refused(json!({ "cycle": [] })).starts_with("cycle"));
    assert!(refused(json!({ "lights": { "AA": { "zoom": 2 } } })).starts_with("lights.AA"));
    assert!(refused(json!({ "lights": { "AA": { "lead": 2 } } })).starts_with("lights.AA.lead"));
    assert!(scene(json!({ "lights": { "AA": { "lead": 0.2 } } })).is_ok());
    assert!(refused(json!({ "lenses": { "cam": { "fov": 5 } } })).starts_with("lenses.cam.fov"));
    assert!(scene(json!({ "lenses": { "cam": { "fov": 40, "portrait": true } } })).is_ok());
    let cue = |c: Value| refused(json!({ "cues": [c] }));
    assert!(cue(json!({ "id": "c", "at": 0, "set": {} })).contains("one value"));
    assert!(
        cue(json!({ "id": "c", "at": 61, "set": { "power": true } })).starts_with("cues[0].at")
    );
    assert!(
        cue(json!({ "id": "c", "at": 0, "only": [], "set": { "power": true } })).contains("only")
    );
    let two = json!({ "id": "c", "at": 0, "set": { "color": "#ffffff", "scene": "Aurora" } });
    assert!(cue(two).contains("at most"));
    assert!(cue(json!({ "id": "c", "at": 0, "set": { "hue": 3 } })).contains("`hue`"));
    assert!(cue(json!({ "id": "c", "at": 0, "set": { "ids": [] } })).contains("unknown field"));
    let stream = json!({ "version": 1, "room": "r", "duration": 9,
        "cues": [{ "id": "c", "at": 0, "set": { "power": true } }] });
    let stream: Scene = serde_json::from_value(stream).unwrap();
    assert!(stream.check().unwrap_err().to_string().starts_with("cues"));
}

#[test]
fn a_cues_scene_writes_no_key_of_the_effects() {
    let s = cues();
    let text = serde_json::to_value(&s).unwrap();
    for key in ["master", "bulbs", "palettes", "cycle"] {
        assert!(text.get(key).is_none(), "{key}");
    }
    assert_eq!(text["mode"], "cues");
    assert_eq!(
        text["cues"][0]["set"],
        json!({ "scene": "Aurora", "hue": 30 })
    );
    let back: Scene = serde_json::from_value(text).unwrap();
    assert_eq!(back, s);
}
