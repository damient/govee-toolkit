//! The run of one action. `data` values go to the web page through the
//! relay. They carry counts and reasons, and no name, address or error text
//! of a light.

use std::fmt::Write as _;
use std::time::Instant;

use axum::http::StatusCode;
use serde_json::{Value, json};
use tokio::sync::mpsc;
use tokio::task::JoinSet;

use super::action::{Action, Kind};
use super::api::{Api, Refused};
use super::guard::{Guard, Limits, Load, Refusal};

/// The `data` of the events before the end.
pub(crate) type Progress = mpsc::UnboundedSender<Value>;

fn failed(refused: &Refused) -> Value {
    let reason = match refused.0 {
        StatusCode::NOT_FOUND => "missing",
        StatusCode::SERVICE_UNAVAILABLE => "unavailable",
        _ => "error",
    };
    json!({ "state": "failed", "reason": reason })
}

fn at<'a>(value: &'a Value, key: &str) -> &'a Value {
    value.get(key).unwrap_or(&Value::Null)
}

fn running(player: &Value) -> bool {
    matches!(at(player, "state").as_str(), Some("playing" | "paused"))
}

/// What the player plays is what `run` started.
fn playing(run: &Kind, player: &Value, scene: Option<&Value>, active: Option<&str>) -> bool {
    let track = at(player, "track").as_str();
    let alone = at(player, "scene").is_null();
    running(player)
        && match run {
            Kind::StageScene { track: want, scene } => {
                track == want.as_deref() && at(player, "scene").as_str() == Some(scene)
            }
            Kind::Track { track: want, .. } => alone && track == Some(want),
            Kind::BasicScene { scene: id } => {
                let want = scene.and_then(|scene| at(scene, "track").as_str());
                alone && want.is_some() && track == want && active == Some(id)
            }
            Kind::Stop | Kind::Pause | Kind::Power { .. } | Kind::Brightness { .. } => false,
        }
}

/// Answers the `data` of the end. `all` holds the limits of all the actions.
pub(crate) async fn run(
    api: &Api,
    guard: &Guard,
    action: Option<Action>,
    all: Limits,
    out: &Progress,
) -> Value {
    let Some(action) = action else {
        return Refusal::Unknown.data();
    };
    match start(api, guard, &action, all, out).await {
        Ok(end) | Err(end) => end,
    }
}

async fn start(
    api: &Api,
    guard: &Guard,
    action: &Action,
    all: Limits,
    out: &Progress,
) -> Result<Value, Value> {
    let player = api.get("/player").await.map_err(|e| failed(&e))?;
    let (scene, active) = match &action.run {
        Kind::BasicScene { scene } => {
            let list = api.get("/basic-scenes").await.map_err(|e| failed(&e))?;
            let found = at(&list, "scenes")
                .as_array()
                .and_then(|scenes| {
                    scenes
                        .iter()
                        .find(|item| at(item, "id").as_str() == Some(scene.as_str()))
                })
                .cloned()
                .ok_or_else(|| json!({ "state": "failed", "reason": "missing" }))?;
            (Some(found), at(&list, "active").as_str().map(str::to_owned))
        }
        // Before the admission: a pause with no show takes no turn.
        Kind::Pause if !running(&player) => {
            return Err(json!({ "state": "failed", "reason": "idle" }));
        }
        _ => (None, None),
    };
    let timed = match &action.run {
        Kind::BasicScene { .. } => scene.as_ref().is_some_and(|s| at(s, "track").is_string()),
        Kind::StageScene { .. } | Kind::Track { .. } => true,
        Kind::Stop | Kind::Pause | Kind::Power { .. } | Kind::Brightness { .. } => false,
    };
    let load = Load {
        timed,
        playing: playing(&action.run, &player, scene.as_ref(), active.as_deref()),
        // With the setting of all the actions, any show of the player counts.
        busy: all.single && running(&player),
        all,
    };
    let _ticket = guard
        .admit(action, load, Instant::now())
        .map_err(|refusal| refusal.data())?;
    out.send(json!({ "state": "started" })).ok();
    let done = json!({ "state": "done", "ok": true });
    match &action.run {
        Kind::BasicScene { .. } => {
            let scene = scene.unwrap_or_default();
            basic(api, &scene, &player).await.map_err(|e| failed(&e))?;
            Ok(lights(api, changes(&scene), out).await)
        }
        Kind::StageScene { track, scene } => {
            clear(api).await;
            let load = match track {
                Some(track) => json!({ "track": track, "scene": scene }),
                None => json!({ "scene": scene }),
            };
            play(api, load).await.map_err(|e| failed(&e))?;
            Ok(done)
        }
        Kind::Track { track, repeat } => {
            clear(api).await;
            play(api, json!({ "track": track, "repeat": repeat }))
                .await
                .map_err(|e| failed(&e))?;
            Ok(done)
        }
        Kind::Stop => match api.post("/player/stop", json!({})).await {
            // Nothing is loaded: nothing plays.
            Ok(_) | Err(Refused(StatusCode::CONFLICT, _)) => Ok(done),
            Err(e) => Err(failed(&e)),
        },
        Kind::Pause if at(&player, "state") == "paused" => Ok(done),
        Kind::Pause => match api.post("/player/pause", json!({})).await {
            Ok(_) => Ok(done),
            Err(e) => Err(failed(&e)),
        },
        Kind::Power { on } => every(api, &json!({ "power": on }), out).await,
        Kind::Brightness { level } => every(api, &json!({ "brightness": level }), out).await,
    }
}

async fn play(api: &Api, load: Value) -> Result<(), Refused> {
    api.post("/player/load", load).await?;
    api.post("/player/play", json!({})).await.map(drop)
}

/// A failed clear leaves the mark of a basic scene on the card, and the run
/// goes on.
async fn clear(api: &Api) {
    api.put("/basic-scenes/active", json!({ "id": null }))
        .await
        .ok();
}

/// The music of a basic scene, as `playBasicScene` in Studio: a scene with
/// no track stops a Stage scene, and the track of a scene starts or resumes.
async fn basic(api: &Api, scene: &Value, player: &Value) -> Result<(), Refused> {
    api.put("/basic-scenes/active", json!({ "id": at(scene, "id") }))
        .await?;
    let under = !at(player, "under").is_null();
    let Some(track) = at(scene, "track").as_str() else {
        if under {
            api.post("/player/lift", json!({})).await?;
        } else if running(player) && !at(player, "scene").is_null() {
            api.post("/player/stop", json!({})).await?;
        }
        return Ok(());
    };
    let repeat = at(scene, "repeat").as_bool().unwrap_or(false);
    let held =
        at(player, "track").as_str() == Some(track) && at(player, "scene").is_null() && !under;
    match at(player, "state").as_str() {
        Some("playing") if held => Ok(()),
        Some("paused") if held => api.post("/player/play", json!({})).await.map(drop),
        _ => play(api, json!({ "track": track, "repeat": repeat })).await,
    }
}

/// The change of each light of a basic scene. A light with no `on` did not
/// answer at the save, and gets nothing.
pub(super) fn changes(scene: &Value) -> Vec<(String, Value)> {
    let lights = at(scene, "lights")
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default();
    lights
        .iter()
        .filter_map(|light| {
            let device = at(light, "device").as_str()?.to_owned();
            let on = at(light, "on").as_bool()?;
            let mut change = json!({ "power": on });
            if on {
                let fields = [
                    ("brightness", "brightness"),
                    ("drawing", "draw"),
                    ("kelvin", "color_temp"),
                    ("color", "color"),
                ];
                for (from, to) in fields {
                    let value = at(light, from);
                    if let (false, Some(fields)) = (value.is_null(), change.as_object_mut()) {
                        fields.insert(to.to_owned(), value.clone());
                        if from != "brightness" {
                            break;
                        }
                    }
                }
            }
            Some((device, change))
        })
        .collect()
}

async fn every(api: &Api, change: &Value, out: &Progress) -> Result<Value, Value> {
    let list = api.get("/devices").await.map_err(|e| failed(&e))?;
    let ids = at(&list, "devices")
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default();
    let targets = ids
        .iter()
        .filter_map(|device| Some((at(device, "id").as_str()?.to_owned(), change.clone())))
        .collect();
    Ok(lights(api, targets, out).await)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Light {
    Applied,
    Offline,
    Failed,
}

/// As in Studio, a light that does not answer now gets nothing.
async fn light(api: Api, device: String, change: Value) -> Light {
    let path = format!("/devices/{}/status", segment(&device));
    match api.get(&path).await {
        Ok(status) if at(&status, "online") == true => {}
        _ => return Light::Offline,
    }
    let mut body = change;
    if let Some(fields) = body.as_object_mut() {
        fields.insert("ids".to_owned(), json!([device]));
        fields.insert("transition".to_owned(), json!(true));
    }
    match api.post("/apply", body).await {
        Ok(answer) if at(&answer, "devices").pointer("/0/ok") == Some(&Value::Bool(true)) => {
            Light::Applied
        }
        _ => Light::Failed,
    }
}

async fn lights(api: &Api, lights: Vec<(String, Value)>, out: &Progress) -> Value {
    let total = lights.len();
    let mut set = JoinSet::new();
    for (device, change) in lights {
        set.spawn(light(api.clone(), device, change));
    }
    let (mut applied, mut offline, mut fails) = (0, 0, 0);
    while let Some(done) = set.join_next().await {
        match done {
            Ok(Light::Applied) => applied += 1,
            Ok(Light::Offline) => offline += 1,
            Ok(Light::Failed) | Err(_) => fails += 1,
        }
        let done = applied + offline + fails;
        out.send(json!({ "state": "progress", "done": done, "total": total }))
            .ok();
    }
    json!({
        "state": "done",
        "ok": fails == 0 && (applied > 0 || total == 0),
        "lights": total,
        "applied": applied,
        "offline": offline,
        "failed": fails,
    })
}

/// A device id is a MAC address or a name: the bytes outside the unreserved
/// set of RFC 3986 go as `%XX`.
pub(super) fn segment(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || b"-._~:".contains(&byte) {
            out.push(char::from(byte));
        } else {
            let _ = write!(out, "%{byte:02X}");
        }
    }
    out
}
