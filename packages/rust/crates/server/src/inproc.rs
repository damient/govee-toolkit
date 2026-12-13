//! Remote access and Autopilot send the requests that a Studio tab sends,
//! through the router in process: the checks, the player and the events stay
//! the same.

use std::fmt::Write as _;

use axum::Router;
use axum::body::{Body, to_bytes};
use axum::http::{Method, Request, StatusCode, header};
use serde_json::{Value, json};
use tower::ServiceExt;

use crate::events::CLIENT;

/// A list of basic scenes can hold 256 scenes of 512 lights.
const BODY_MAX: usize = 32 * 1024 * 1024;

/// `client` goes in the `X-Studio-Client` header of each request, and so in
/// the `client` of the events that the request causes.
#[derive(Debug, Clone)]
pub(crate) struct Api {
    pub(crate) app: Router,
    pub(crate) client: &'static str,
    /// The `X-Studio-Origin` of each request: what the requests come from.
    pub(crate) origin: Option<String>,
}

/// The status and the `error` of a refused request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Refused(pub(crate) StatusCode, pub(crate) String);

impl Api {
    /// A request in process carries no peer, so the share guard admits it.
    pub(crate) async fn call(
        &self,
        method: Method,
        path: &str,
        body: Option<Value>,
    ) -> Result<Value, Refused> {
        let mut request = Request::builder()
            .method(method)
            .uri(format!("/api{path}"))
            .header(CLIENT, self.client);
        if let Some(origin) = &self.origin {
            request = request.header(crate::events::ORIGIN, origin);
        }
        let request = request
            .header(header::CONTENT_TYPE, "application/json")
            .body(body.map_or_else(Body::empty, |body| Body::from(body.to_string())))
            .map_err(|e| Refused(StatusCode::BAD_REQUEST, e.to_string()))?;
        let internal = |error: String| Refused(StatusCode::INTERNAL_SERVER_ERROR, error);
        let response = match self.app.clone().oneshot(request).await {
            Ok(response) => response,
            Err(never) => match never {},
        };
        let status = response.status();
        let bytes = to_bytes(response.into_body(), BODY_MAX)
            .await
            .map_err(|e| internal(e.to_string()))?;
        let value: Value = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
        if status.is_success() {
            return Ok(value);
        }
        let error = value
            .get("error")
            .and_then(Value::as_str)
            .unwrap_or_else(|| status.canonical_reason().unwrap_or("error"));
        Err(Refused(status, error.to_owned()))
    }

    pub(crate) async fn get(&self, path: &str) -> Result<Value, Refused> {
        self.call(Method::GET, path, None).await
    }

    pub(crate) async fn post(&self, path: &str, body: Value) -> Result<Value, Refused> {
        self.call(Method::POST, path, Some(body)).await
    }

    pub(crate) async fn put(&self, path: &str, body: Value) -> Result<Value, Refused> {
        self.call(Method::PUT, path, Some(body)).await
    }
}

pub(crate) fn at<'a>(value: &'a Value, key: &str) -> &'a Value {
    value.get(key).unwrap_or(&Value::Null)
}

pub(crate) fn running(player: &Value) -> bool {
    matches!(at(player, "state").as_str(), Some("playing" | "paused"))
}

/// `path` on the player of `room`. `None`: the player of the default output.
pub(crate) fn of_room(path: &str, room: Option<&str>) -> String {
    of_player(path, "room", room)
}

/// `path` with the query `key=value`, or `path` alone for `None`.
pub(crate) fn of_player(path: &str, key: &str, value: Option<&str>) -> String {
    match value {
        Some(value) => format!("{path}?{key}={}", encode(value, b"-._~")),
        None => path.to_owned(),
    }
}

/// The bytes outside ASCII letters, digits and `keep` go as `%XX`.
fn encode(text: &str, keep: &[u8]) -> String {
    let mut out = String::with_capacity(text.len());
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || keep.contains(&byte) {
            out.push(char::from(byte));
        } else {
            let _ = write!(out, "%{byte:02X}");
        }
    }
    out
}

/// The body of `/player/load` for a Stage scene.
pub(crate) fn stage_load(track: Option<&str>, scene: &str) -> Value {
    match track {
        Some(track) => json!({ "track": track, "scene": scene }),
        None => json!({ "scene": scene }),
    }
}

/// The basic scene `id`, and the answer of `/basic-scenes`. `None`: no
/// scene has this id.
pub(crate) async fn basic_scene(api: &Api, id: &str) -> Result<Option<(Value, Value)>, Refused> {
    let answer = api.get("/basic-scenes").await?;
    let found = at(&answer, "scenes")
        .as_array()
        .and_then(|scenes| {
            scenes
                .iter()
                .find(|scene| at(scene, "id").as_str() == Some(id))
        })
        .cloned();
    Ok(found.map(|scene| (scene, answer)))
}

/// `true` when `/apply` sets `change` on `device`.
pub(crate) async fn apply_one(api: &Api, device: &str, change: Value, transition: Value) -> bool {
    let mut body = change;
    if let Some(fields) = body.as_object_mut() {
        fields.insert("ids".to_owned(), json!([device]));
        fields.insert("transition".to_owned(), transition);
    }
    api.post("/apply", body)
        .await
        .is_ok_and(|answer| at(&answer, "devices").pointer("/0/ok") == Some(&Value::Bool(true)))
}

pub(crate) async fn play(api: &Api, load: Value, room: Option<&str>) -> Result<(), Refused> {
    api.post(&of_room("/player/load", room), load).await?;
    api.post(&of_room("/player/play", room), json!({}))
        .await
        .map(drop)
}

/// The music of a basic scene, as `playBasicScene` in Studio: a scene with
/// no track stops a Stage scene, and the track of a scene starts or resumes.
/// With `keep_show`, a scene with no track leaves the show of the player:
/// the show of a program of Autopilot goes on around the scene. `player` is
/// the state of the player of `room`.
pub(crate) async fn basic(
    api: &Api,
    scene: &Value,
    player: &Value,
    keep_show: bool,
    room: Option<&str>,
) -> Result<(), Refused> {
    let on = |path: &str| of_room(path, room);
    api.put("/basic-scenes/active", json!({ "id": at(scene, "id") }))
        .await?;
    let under = !at(player, "under").is_null();
    let Some(track) = at(scene, "track").as_str() else {
        if keep_show {
            return Ok(());
        }
        if under {
            api.post(&on("/player/lift"), json!({})).await?;
        } else if running(player) && !at(player, "scene").is_null() {
            api.post(&on("/player/stop"), json!({})).await?;
        }
        return Ok(());
    };
    let repeat = at(scene, "repeat").as_bool().unwrap_or(false);
    let held =
        at(player, "track").as_str() == Some(track) && at(player, "scene").is_null() && !under;
    match at(player, "state").as_str() {
        Some("playing") if held => Ok(()),
        Some("paused") if held => api.post(&on("/player/play"), json!({})).await.map(drop),
        _ => play(api, json!({ "track": track, "repeat": repeat }), room).await,
    }
}

/// The change of each light of a basic scene. A light with no `on` did not
/// answer at the save, and gets nothing.
pub(crate) fn changes(scene: &Value) -> Vec<(String, Value)> {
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

/// A device id is a MAC address or a name: the bytes outside the unreserved
/// set of RFC 3986 go as `%XX`.
pub(crate) fn segment(text: &str) -> String {
    encode(text, b"-._~:")
}
