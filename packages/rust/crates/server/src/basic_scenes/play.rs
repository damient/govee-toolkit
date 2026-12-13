//! `POST /api/basic-scenes/{id}/play`: the music step and the lights of a
//! basic scene, in one request. It goes through the router in process, as
//! remote access and Autopilot do, so the checks and the events stay the same.

use std::sync::Arc;

use axum::extract::Path;
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::{Extension, Json};
use futures_util::future::join_all;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::inproc::{Api, Refused, at, basic, basic_scene, changes, of_room, program_show};
use crate::share::Share;
use crate::{events, refuse};

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Press {
    /// As the `transition` of `/apply`: `true`, `false` or milliseconds.
    #[serde(default = "on")]
    transition: Value,
}

fn on() -> Value {
    Value::Bool(true)
}

pub(crate) async fn play(
    Extension(share): Extension<Arc<Share>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(press): Json<Press>,
) -> Response {
    let Some(app) = share.app() else {
        return refuse(StatusCode::SERVICE_UNAVAILABLE, "the server is starting");
    };
    let client = events::client(&headers).unwrap_or_default().to_owned();
    let api = Api {
        app,
        client: client.into(),
        origin: None,
    };
    match run(&api, &id, press.transition).await {
        Ok(answer) => Json(answer).into_response(),
        Err(Refused(status, error)) => refuse(status, &error),
    }
}

/// Answers `{ "player", "devices" }`: the state of the player of the room
/// of the scene, and one outcome of `/apply` per light that got a change.
async fn run(api: &Api, id: &str, transition: Value) -> Result<Value, Refused> {
    let missing = || {
        Refused(
            StatusCode::NOT_FOUND,
            "no basic scene has this id".to_owned(),
        )
    };
    let (scene, list) = basic_scene(api, id).await?.ok_or_else(missing)?;
    let room = at(&scene, "room").as_str();
    let player = api.get(&of_room("/player", room)).await?;
    // The scene is active and the player holds its track alone: a press
    // pauses or resumes the track, and the lights keep their state.
    let track = at(&scene, "track").as_str();
    let holds = track.is_some()
        && at(&player, "track").as_str() == track
        && at(&player, "scene").is_null()
        && at(&list, "active").as_str() == Some(id);
    let toggle = match at(&player, "state").as_str() {
        Some("playing") if holds => Some("/player/pause"),
        Some("paused") if holds => Some("/player/play"),
        _ => None,
    };
    if let Some(path) = toggle {
        let player = api.post(&of_room(path, room), json!({})).await?;
        return Ok(json!({ "player": player, "devices": [] }));
    }
    let keep_show = program_show(api).await;
    basic(api, &scene, &player, keep_show, room).await?;
    let named = Api {
        origin: Some(format!("basic:{id}")),
        ..api.clone()
    };
    let devices = lights(&named, &scene, &transition).await;
    let player = api.get(&of_room("/player", room)).await?;
    Ok(json!({ "player": player, "devices": devices }))
}

/// The lights that take one change share one request. A refused request
/// fails each of its lights.
async fn lights(api: &Api, scene: &Value, transition: &Value) -> Vec<Value> {
    let mut groups: Vec<(Value, Vec<String>)> = Vec::new();
    for (device, change) in changes(scene) {
        match groups.iter_mut().find(|(same, _)| *same == change) {
            Some((_, ids)) => ids.push(device),
            None => groups.push((change, vec![device])),
        }
    }
    let sends = groups.into_iter().map(|(mut change, ids)| async move {
        if let Some(fields) = change.as_object_mut() {
            fields.insert("ids".to_owned(), json!(ids));
            fields.insert("transition".to_owned(), transition.clone());
        }
        match api.post("/apply", change).await {
            Ok(answer) => at(&answer, "devices").as_array().cloned().unwrap_or_default(),
            Err(Refused(_, error)) => ids
                .iter()
                .map(|id| json!({ "id": id, "ok": false, "error": { "code": "refused", "message": error } }))
                .collect(),
        }
    });
    join_all(sends).await.into_iter().flatten().collect()
}
