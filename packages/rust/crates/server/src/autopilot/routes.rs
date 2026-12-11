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

async fn stop(State(autopilot): State<Arc<Autopilot>>) -> Response {
    match autopilot.stop().await {
        Ok(()) => answer(&autopilot),
        Err(refusal) => refused(refusal),
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Play {
    scene: Option<Scene>,
    #[serde(default)]
    duration_s: Option<u32>,
}

async fn play(State(autopilot): State<Arc<Autopilot>>, Json(body): Json<Play>) -> Response {
    match autopilot.force(body.scene, body.duration_s) {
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

/// A request of the player that a user sends stops the program, as a
/// change of a light of the room does. The engine reads that change from
/// the `applied` event, so the send path of `lan` takes no extra work.
pub(crate) async fn watch(
    State(autopilot): State<Arc<Autopilot>>,
    request: Request,
    next: Next,
) -> Response {
    let method = request.method();
    let path = request.uri().path();
    let player = (method == Method::POST || method == Method::PUT)
        && PLAYER.iter().any(|route| path.ends_with(route));
    let client = player.then(|| events::client(request.headers()).map(str::to_owned));
    let response = next.run(request).await;
    if let Some(client) = client
        && response.status() != StatusCode::NOT_FOUND
        && response.status().is_success()
    {
        autopilot.touched(client.as_deref());
    }
    response
}
