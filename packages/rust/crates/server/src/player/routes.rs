//! The routes of `/api/player`.

use std::sync::{Arc, Arc as Shared};

use axum::extract::{DefaultBodyLimit, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post, put};
use axum::{Json, Router};
use serde::Deserialize;

use super::engine::{Audio, Load, Refusal, Session};
use super::lights::plans;
use super::{Loaded, OutputChange, Player, Refused};
use crate::events::client;
use crate::library::tracks::{music_of, read_music};
use crate::library::{Failure, Library, Place, SCENE_MAX, blocking};
use crate::stage::{Music, RoomPixels, Scene};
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
        Err(Refused::NotLoaded) => refuse(StatusCode::CONFLICT, "load a track first"),
        Err(Refused::Invalid(error)) => refuse(StatusCode::BAD_REQUEST, &error),
    }
}

async fn state(State(sources): State<Sources>) -> Response {
    Json(sources.player.state()).into_response()
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct LoadBody {
    /// Without a track, the scene is one of `scenes/` and plays on a
    /// silent clock.
    #[serde(default)]
    track: Option<String>,
    /// Without a scene, the track plays alone.
    #[serde(default)]
    scene: Option<String>,
    /// The track starts again at its end. A track alone only: a scene
    /// plays once.
    #[serde(default)]
    repeat: bool,
    /// A scene with no track goes over a track alone, and a track alone
    /// goes under a scene with no track, in place of a replacement.
    #[serde(default)]
    mix: bool,
}

/// The audio and the music of the track, or the silence of a scene with no
/// track.
fn sound(library: &Library, track: Option<&str>, scene: &Scene) -> Result<(Audio, Music), Failure> {
    let Some(id) = track else {
        let duration = scene.duration.ok_or_else(|| {
            Failure::Invalid("duration: a scene with no track must give its duration".to_owned())
        })?;
        let audio = Audio {
            path: None,
            duration,
        };
        return Ok((audio, Music::silent(duration)));
    };
    let (dir, track) = library.track(id)?;
    let music = music_of(&read_music(&dir)?).map_err(Failure::Invalid)?;
    let audio = Audio {
        path: Some(dir.join(&track.audio)),
        duration: track.duration,
    };
    Ok((audio, music))
}

fn read(sources: &Sources, track: Option<&str>, scene: &str) -> Result<Load, Failure> {
    let library = &sources.library;
    let place = track.map_or(Place::Free, |id| Place::Track(id.to_owned()));
    let scene = library.scene(&place, scene)?;
    library.fit_cues(&place, &scene)?;
    let (audio, music) = sound(library, track, &scene)?;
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
        audio,
        music: Shared::new(music),
        plans: plans(&scene, &room, &skus),
        modules: library.modules()?,
        devices,
        scene,
        room,
    })
}

/// The session that `load` created, or why the engine refused it.
type Opened = Result<Box<dyn Session>, Refusal>;

/// Creates the session of `body`, and answers what it loaded.
fn open(sources: &Sources, body: LoadBody) -> Result<(Opened, Loaded), Failure> {
    let engine = sources.player.engine();
    let Some(scene) = body.scene else {
        let Some(id) = body.track else {
            return Err(Failure::Invalid("name a track, a scene or both".to_owned()));
        };
        let (dir, track) = sources.library.track(&id)?;
        let audio = Audio {
            path: Some(dir.join(&track.audio)),
            duration: track.duration,
        };
        let loaded = Loaded {
            track: Some(id),
            scene: None,
            room: None,
            repeat: body.repeat,
        };
        return Ok((engine.listen(audio), loaded));
    };
    if body.repeat {
        return Err(Failure::Invalid(
            "a scene plays once: `repeat` takes a track alone".to_owned(),
        ));
    }
    let load = read(sources, body.track.as_deref(), &scene)?;
    let room = load.scene.room.clone();
    let loaded = Loaded {
        track: body.track,
        scene: Some(scene),
        room: Some(room),
        repeat: false,
    };
    Ok((engine.load(load), loaded))
}

/// Reads the track, and the music data and the scene when the body names
/// one, and creates the session. Opens no output.
async fn load(
    State(sources): State<Sources>,
    headers: HeaderMap,
    Json(body): Json<LoadBody>,
) -> Response {
    let shared = sources.clone();
    let mix = body.mix;
    let loaded = blocking(move || open(&shared, body)).await;
    let player = &sources.player;
    match loaded {
        Ok((Ok(session), loaded)) if mix => {
            Json(player.layer(session, loaded, client(&headers))).into_response()
        }
        Ok((Ok(session), loaded)) => {
            Json(player.load(session, loaded, client(&headers))).into_response()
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

async fn lift(State(sources): State<Sources>, headers: HeaderMap) -> Response {
    answer(sources.player.lift(client(&headers)))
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

/// A `cues` scene fits the lights of the room and the loaded track first.
async fn scene(State(sources): State<Sources>, Json(scene): Json<Scene>) -> Response {
    let state = sources.player.state();
    let place = match state.get("track").and_then(serde_json::Value::as_str) {
        Some(track) => Place::Track(track.to_owned()),
        None => Place::Free,
    };
    let library = Arc::clone(&sources.library);
    let fits = scene.clone();
    if let Err(failure) = blocking(move || library.fit_cues(&place, &fits)).await {
        return failure.into_response();
    }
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
        .route("/player/lift", post(lift))
        .route("/player/seek", post(seek))
        .route(
            "/player/scene",
            put(scene).layer(DefaultBodyLimit::max(SCENE_MAX)),
        )
        .route("/player/output", put(output))
        .route("/player/ws", get(super::ws::upgrade))
        .with_state(sources)
}
