//! The run of one action. `data` values go to the web page through the
//! relay. They carry counts and reasons, and no name, address or error text
//! of a light.

use std::time::Instant;

use axum::http::StatusCode;
use serde_json::{Value, json};
use tokio::sync::mpsc;
use tokio::task::JoinSet;

use super::action::{Action, Kind};
use super::guard::{Guard, Limits, Load, Refusal};
use crate::inproc::{Api, Refused, at, basic, changes, of_player, of_room, play, running, segment};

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
            Kind::Stop { .. }
            | Kind::Pause { .. }
            | Kind::Power { .. }
            | Kind::Brightness { .. } => false,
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
    let api = &Api {
        origin: Some(format!("remote:{}", action.id)),
        ..api.clone()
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
    let room = match &action.run {
        Kind::Track { room, .. } | Kind::Stop { room } | Kind::Pause { room } => room.as_deref(),
        _ => None,
    };
    if let Some(room) = room {
        find_room(api, room).await?;
    }
    let player = api
        .get(&of_room("/player", room))
        .await
        .map_err(|e| failed(&e))?;
    let reached = match &action.run {
        Kind::Stop { .. } | Kind::Pause { .. } => reach(api, room, &player).await?,
        _ => Vec::new(),
    };
    let (scene, active) = match &action.run {
        Kind::BasicScene { scene } => {
            let (found, active) = basic_scene(api, scene).await?;
            (Some(found), active)
        }
        // Before the admission: a pause with no show takes no turn.
        Kind::Pause { .. } if !reached.iter().any(|one| running(&one.state)) => {
            return Err(json!({ "state": "failed", "reason": "idle" }));
        }
        _ => (None, None),
    };
    let timed = match &action.run {
        Kind::BasicScene { .. } => scene.as_ref().is_some_and(|s| at(s, "track").is_string()),
        Kind::StageScene { .. } | Kind::Track { .. } => true,
        Kind::Stop { .. } | Kind::Pause { .. } | Kind::Power { .. } | Kind::Brightness { .. } => {
            false
        }
    };
    let shows = running(&player) || reached.iter().any(|one| running(&one.state));
    let load = Load {
        timed,
        playing: playing(&action.run, &player, scene.as_ref(), active.as_deref()),
        // With the setting of all the actions, any show of the player counts.
        busy: all.single && shows,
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
            let keep_show = program_show(api).await;
            basic(api, &scene, &player, keep_show, None)
                .await
                .map_err(|e| failed(&e))?;
            Ok(lights(api, changes(&scene), out).await)
        }
        Kind::StageScene { track, scene } => {
            clear(api).await;
            let load = match track {
                Some(track) => json!({ "track": track, "scene": scene }),
                None => json!({ "scene": scene }),
            };
            play(api, load, None).await.map_err(|e| failed(&e))?;
            Ok(done)
        }
        Kind::Track {
            track,
            repeat,
            room,
        } => {
            clear(api).await;
            play(
                api,
                json!({ "track": track, "repeat": repeat }),
                room.as_deref(),
            )
            .await
            .map_err(|e| failed(&e))?;
            Ok(done)
        }
        Kind::Stop { .. } => halt(api, &reached, false).await.map(|()| done),
        Kind::Pause { .. } => halt(api, &reached, true).await.map(|()| done),
        Kind::Power { on, room } => every(api, room.as_deref(), &json!({ "power": on }), out).await,
        Kind::Brightness { level, room } => {
            every(api, room.as_deref(), &json!({ "brightness": level }), out).await
        }
    }
}

/// The basic scene `id`, and the id of the active basic scene.
async fn basic_scene(api: &Api, id: &str) -> Result<(Value, Option<String>), Value> {
    let list = api.get("/basic-scenes").await.map_err(|e| failed(&e))?;
    let found = at(&list, "scenes")
        .as_array()
        .and_then(|scenes| {
            scenes
                .iter()
                .find(|item| at(item, "id").as_str() == Some(id))
        })
        .cloned()
        .ok_or_else(|| json!({ "state": "failed", "reason": "missing" }))?;
    Ok((found, at(&list, "active").as_str().map(str::to_owned)))
}

/// Stops each player of `reached`, or pauses each one that plays.
async fn halt(api: &Api, reached: &[Reached], pause: bool) -> Result<(), Value> {
    for one in reached {
        let result = if pause {
            if at(&one.state, "state") != "playing" {
                continue;
            }
            api.post(&one.path("/player/pause"), json!({})).await
        } else {
            api.post(&one.path("/player/stop"), json!({})).await
        };
        match result {
            // Nothing is loaded: nothing plays.
            Ok(_) | Err(Refused(StatusCode::CONFLICT, _)) => {}
            Err(e) => return Err(failed(&e)),
        }
    }
    Ok(())
}

/// A program of Autopilot plays its show: a basic scene goes on its lights
/// and leaves the show on the others.
async fn program_show(api: &Api) -> bool {
    let Ok(autopilot) = api.get("/autopilot").await else {
        return false;
    };
    let running = at(at(&autopilot, "status"), "running");
    running.as_array().is_some_and(|list| {
        list.iter().any(|program| {
            at(program, "player") == true
                && matches!(
                    at(program, "scene").get("kind").and_then(Value::as_str),
                    Some("stage")
                )
        })
    })
}

/// A failed clear leaves the mark of a basic scene on the card, and the run
/// goes on.
async fn clear(api: &Api) {
    api.put("/basic-scenes/active", json!({ "id": null }))
        .await
        .ok();
}

/// Each light, or each light of `room`. A room that is gone fails with
/// `missing`.
async fn every(
    api: &Api,
    room: Option<&str>,
    change: &Value,
    out: &Progress,
) -> Result<Value, Value> {
    let ids: Vec<String> = match room {
        None => {
            let list = api.get("/devices").await.map_err(|e| failed(&e))?;
            ids_of(at(&list, "devices"), "id")
        }
        Some(room) => {
            let found = find_room(api, room).await?;
            at(&found, "devices")
                .as_array()
                .map(Vec::as_slice)
                .unwrap_or_default()
                .iter()
                .filter_map(|id| id.as_str().map(str::to_owned))
                .collect()
        }
    };
    let targets = ids.into_iter().map(|id| (id, change.clone())).collect();
    Ok(lights(api, targets, out).await)
}

/// A room that is gone fails with `missing`.
async fn find_room(api: &Api, room: &str) -> Result<Value, Value> {
    let list = api.get("/rooms").await.map_err(|e| failed(&e))?;
    at(&list, "rooms")
        .as_array()
        .and_then(|rooms| rooms.iter().find(|item| at(item, "id") == room))
        .cloned()
        .ok_or_else(|| json!({ "state": "failed", "reason": "missing" }))
}

/// A player that a stop or a pause reaches, and its state.
struct Reached {
    key: &'static str,
    value: Option<String>,
    state: Value,
}

impl Reached {
    fn path(&self, path: &str) -> String {
        of_player(path, self.key, self.value.as_deref())
    }
}

/// The player of `room`, whose state is `player`, or every player.
async fn reach(api: &Api, room: Option<&str>, player: &Value) -> Result<Vec<Reached>, Value> {
    if let Some(room) = room {
        return Ok(vec![Reached {
            key: "room",
            value: Some(room.to_owned()),
            state: player.clone(),
        }]);
    }
    let list = api.get("/players").await.map_err(|e| failed(&e))?;
    let players = at(&list, "players").as_array().map(Vec::as_slice);
    Ok(players
        .unwrap_or_default()
        .iter()
        .map(|state| Reached {
            key: "device",
            value: at(state, "device").as_str().map(str::to_owned),
            state: state.clone(),
        })
        .collect())
}

fn ids_of(list: &Value, key: &str) -> Vec<String> {
    list.as_array()
        .map(Vec::as_slice)
        .unwrap_or_default()
        .iter()
        .filter_map(|item| at(item, key).as_str().map(str::to_owned))
        .collect()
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
