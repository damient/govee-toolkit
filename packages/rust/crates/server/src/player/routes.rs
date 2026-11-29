//! The routes of `/api/player`.

use std::fs;
use std::sync::{Arc, Arc as Shared};

use axum::extract::{DefaultBodyLimit, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post, put};
use axum::{Json, Router};
use govee_toolkit_stage::{RoomPixels, Scene};
use serde::Deserialize;

use super::engine::{Load, Refusal};
use super::lights::plans;
use super::{Loaded, OutputChange, Player, Refused};
use crate::events::client;
use crate::library::tracks::music_of;
use crate::library::{Failure, Library, SCENE_MAX, blocking};
use crate::{facts, refuse, rooms, stages};

/// What `load` reads.
#[derive(Debug, Clone)]
pub(crate) struct Sources {
    pub(crate) player: Arc<Player>,
    pub(crate) library: Arc<Library>,
    pub(crate) rooms: Arc<rooms::Store>,
    pub(crate) stages: Arc<stages::Store>,
}

fn answer(result: Result<serde_json::Value, Refused>) -> Response {
    match result {
        Ok(state) => Json(state).into_response(),
        Err(Refused::NotLoaded) => refuse(StatusCode::CONFLICT, "load a scene first"),
        Err(Refused::Invalid(error)) => refuse(StatusCode::BAD_REQUEST, &error),
    }
}

async fn state(State(sources): State<Sources>) -> Response {
    Json(sources.player.state()).into_response()
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct LoadBody {
    track: String,
    scene: String,
}

fn read(sources: &Sources, body: &LoadBody) -> Result<Load, Failure> {
    let library = &sources.library;
    let (dir, track) = library.track(&body.track)?;
    let scene = library.scene(&body.track, &body.scene)?;
    let music = music_of(&fs::read(dir.join("music.json"))?).map_err(Failure::Invalid)?;
    let devices = sources.rooms.get().devices(&scene.room).unwrap_or_default();
    let stage = sources
        .stages
        .get()
        .stage(&scene.room)
        .cloned()
        .ok_or_else(|| {
            Failure::Conflict(
                "the room of the scene has no layout: place its lights first".to_owned(),
            )
        })?;
    let skus = facts::skus(library.folder().storage());
    let room = RoomPixels::build(&stage, &facts::room(&devices, &skus));
    Ok(Load {
        audio: dir.join(&track.audio),
        duration: track.duration,
        music: Shared::new(music),
        plans: plans(&scene, &room, &skus),
        modules: library.modules()?,
        scene,
        room,
    })
}

/// Reads the track, the music data and the scene, and creates the
/// session. Opens no output.
async fn load(
    State(sources): State<Sources>,
    headers: HeaderMap,
    Json(body): Json<LoadBody>,
) -> Response {
    let shared = sources.clone();
    let loaded = blocking(move || {
        let load = read(&shared, &body)?;
        let room = load.scene.room.clone();
        let session = shared.player.engine().load(load);
        Ok((
            session,
            Loaded {
                track: body.track,
                scene: body.scene,
                room,
            },
        ))
    })
    .await;
    match loaded {
        Ok((Ok(session), loaded)) => {
            Json(sources.player.load(session, loaded, client(&headers))).into_response()
        }
        Ok((Err(Refusal::Invalid(error)), _)) => refuse(StatusCode::BAD_REQUEST, &error),
        Err(failure) => failure.into_response(),
    }
}

async fn play(State(sources): State<Sources>, headers: HeaderMap) -> Response {
    answer(sources.player.play(client(&headers)))
}

async fn pause(State(sources): State<Sources>, headers: HeaderMap) -> Response {
    answer(sources.player.pause(client(&headers)))
}

async fn stop(State(sources): State<Sources>, headers: HeaderMap) -> Response {
    answer(sources.player.stop(client(&headers)))
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Seek {
    t: f64,
}

async fn seek(
    State(sources): State<Sources>,
    headers: HeaderMap,
    Json(body): Json<Seek>,
) -> Response {
    answer(sources.player.seek(body.t, client(&headers)))
}

async fn scene(State(sources): State<Sources>, Json(scene): Json<Scene>) -> Response {
    answer(sources.player.scene(scene))
}

async fn output(
    State(sources): State<Sources>,
    headers: HeaderMap,
    Json(change): Json<OutputChange>,
) -> Response {
    Json(sources.player.output(change, client(&headers))).into_response()
}

pub(crate) fn routes(sources: Sources) -> Router {
    Router::new()
        .route("/player", get(state))
        .route("/player/load", post(load))
        .route("/player/play", post(play))
        .route("/player/pause", post(pause))
        .route("/player/stop", post(stop))
        .route("/player/seek", post(seek))
        .route(
            "/player/scene",
            put(scene).layer(DefaultBodyLimit::max(SCENE_MAX)),
        )
        .route("/player/output", put(output))
        .route("/player/ws", get(super::ws::upgrade))
        .with_state(sources)
}
