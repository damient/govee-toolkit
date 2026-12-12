//! `/api/autopilot`, and the watch of the requests that change the player.

use std::sync::Arc;

use axum::extract::{Request, State};
use axum::http::{Method, StatusCode};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post, put};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::json;

use super::model::Scene;
use super::{Autopilot, File, Store};
use crate::store::{Refusal, add, remove, replace};
use crate::{events, refuse, storage};

/// The routes of the player that change what the lights show.
const PLAYER: [&str; 7] = [
    "/player/load",
    "/player/play",
    "/player/pause",
    "/player/stop",
    "/player/seek",
    "/player/lift",
    "/player/scene",
];

fn answer(autopilot: &Autopilot) -> Response {
    let file = autopilot.store.get();
    Json(json!({
        "enabled": autopilot.enabled(),
        "programs": file.programs,
        "active": file.active,
        "status": autopilot.status(),
    }))
    .into_response()
}

fn refused(Refusal(status, error): Refusal) -> Response {
    refuse(status, &error)
}

async fn read(State(autopilot): State<Arc<Autopilot>>) -> Response {
    answer(&autopilot)
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Switch {
    enabled: bool,
}

async fn switch(State(autopilot): State<Arc<Autopilot>>, Json(body): Json<Switch>) -> Response {
    let server = Arc::clone(&autopilot.server);
    let written = storage::blocking(move || {
        server.changed(|server| server.settings.autopilot = body.enabled)
    })
    .await;
    match written {
        Ok(Some(_)) => events::changed(answer(&autopilot), vec!["autopilot"]),
        Ok(None) => answer(&autopilot),
        Err(error) => crate::refuse_io(&error),
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Start {
    program: String,
}

async fn start(State(autopilot): State<Arc<Autopilot>>, Json(body): Json<Start>) -> Response {
    match autopilot.start(&body.program).await {
        Ok(()) => answer(&autopilot),
        Err(refusal) => refused(refusal),
    }
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct Stop {
    /// Without it, every program that runs.
    #[serde(default)]
    program: Option<String>,
}

/// An empty body stops every program.
async fn stop(State(autopilot): State<Arc<Autopilot>>, body: axum::body::Bytes) -> Response {
    let body: Stop = if body.iter().all(u8::is_ascii_whitespace) {
        Stop::default()
    } else {
        match serde_json::from_slice(&body) {
            Ok(body) => body,
            Err(error) => return refuse(StatusCode::BAD_REQUEST, &error.to_string()),
        }
    };
    match autopilot.stop(body.program.as_deref()).await {
        Ok(()) => answer(&autopilot),
        Err(refusal) => refused(refusal),
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Play {
    /// Without it, the one program that runs.
    #[serde(default)]
    program: Option<String>,
    scene: Option<Scene>,
    #[serde(default)]
    duration_s: Option<u32>,
}

async fn play(State(autopilot): State<Arc<Autopilot>>, Json(body): Json<Play>) -> Response {
    match autopilot.force(body.program.as_deref(), body.scene, body.duration_s) {
        Ok(()) => answer(&autopilot),
        Err(refusal) => refused(refusal),
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Release {
    /// Without it, the one program that runs.
    #[serde(default)]
    program: Option<String>,
    /// Without it, everything that users hold.
    #[serde(default)]
    id: Option<String>,
}

async fn release(State(autopilot): State<Arc<Autopilot>>, Json(body): Json<Release>) -> Response {
    match autopilot.give_back(body.program.as_deref(), body.id.as_deref()) {
        Ok(()) => answer(&autopilot),
        Err(refusal) => refused(refusal),
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct LevelBody {
    /// Without it, the one program that runs.
    #[serde(default)]
    program: Option<String>,
    level: u8,
}

async fn level(State(autopilot): State<Arc<Autopilot>>, Json(body): Json<LevelBody>) -> Response {
    match autopilot.set_level(body.program.as_deref(), body.level) {
        Ok(()) => answer(&autopilot),
        Err(refusal) => refused(refusal),
    }
}

pub(crate) fn routes(autopilot: Arc<Autopilot>) -> Router {
    let store: Arc<Store> = Arc::clone(&autopilot.store);
    Router::new()
        .route("/autopilot", get(read).put(switch))
        .route("/autopilot/start", post(start))
        .route("/autopilot/stop", post(stop))
        .route("/autopilot/play", post(play))
        .route("/autopilot/release", post(release))
        .route("/autopilot/level", put(level))
        .with_state(autopilot)
        .merge(
            Router::new()
                .route("/autopilot/programs", post(add::<File>))
                .route(
                    "/autopilot/programs/{id}",
                    put(replace::<File>).delete(remove::<File>),
                )
                .with_state(store),
        )
}

/// The longest answer of a route of the player that the watch reads.
const STATE_MAX: usize = 1024 * 1024;

/// A request of the player that a user sends takes the player from the
/// program that holds it. The answer is the state of the player, which
/// names its audio output. The engine reads a change of a light from the
/// `applied` event, so the send path of `lan` takes no extra work.
pub(crate) async fn watch(
    State(autopilot): State<Arc<Autopilot>>,
    request: Request,
    next: Next,
) -> Response {
    let method = request.method();
    let path = request.uri().path();
    let player = (method == Method::POST || method == Method::PUT)
        && PLAYER.iter().any(|route| path.ends_with(route));
    let path = path.to_owned();
    let client = player.then(|| events::client(request.headers()).map(str::to_owned));
    let response = next.run(request).await;
    let Some(client) = client.filter(|_| response.status().is_success()) else {
        return response;
    };
    let (parts, body) = response.into_parts();
    let Ok(bytes) = axum::body::to_bytes(body, STATE_MAX).await else {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    };
    let state: serde_json::Value = serde_json::from_slice(&bytes).unwrap_or_default();
    let device = state.get("device").and_then(serde_json::Value::as_str);
    autopilot.touched_player(client.as_deref(), &path, device);
    Response::from_parts(parts, axum::body::Body::from(bytes))
}
