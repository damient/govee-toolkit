//! The routes of `/api/player`.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;

use axum::extract::{DefaultBodyLimit, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post, put};
use axum::{Json, Router};
use serde::Deserialize;

use super::engine::{Audio, FULL, Hold, Load, Refusal, Session};
use super::lights::plans;
use super::palettes::SceneLibrary;
use super::players::Target;
use super::{Loaded, OutputChange, Player, Players, Refused};
use crate::events::client;
use crate::library::tracks::{music_of, read_music};
use crate::library::{Failure, Library, Place, SCENE_MAX, blocking};
use crate::stage::{Music, RoomPixels, Scene};
use crate::{facts, refuse, rooms, server, stages};

#[derive(Debug, Clone)]
pub(crate) struct Sources {
    pub(crate) players: Arc<Players>,
    pub(crate) library: Arc<Library>,
    pub(crate) rooms: Arc<rooms::Store>,
    pub(crate) stages: Arc<stages::Store>,
    pub(crate) server: Arc<server::Store>,
}

fn answer(result: Result<serde_json::Value, Refused>) -> Response {
    match result {
        Ok(state) => Json(state).into_response(),
        Err(Refused::NotLoaded) => refuse(StatusCode::CONFLICT, "load a track first"),
        Err(Refused::Invalid(error)) => refuse(StatusCode::BAD_REQUEST, &error),
    }
}

type At = Query<Target>;

async fn state(State(sources): State<Sources>, Query(target): At) -> Response {
    Json(sources.players.of(&target).state()).into_response()
}

async fn states(State(sources): State<Sources>) -> Response {
    Json(sources.players.states()).into_response()
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct LoadBody {
    /// Without a track, the scene is one of `scenes/` on a silent clock.
    #[serde(default)]
    track: Option<String>,
    /// Without a scene, the track plays alone.
    #[serde(default)]
    scene: Option<String>,
    /// A track alone only: a scene plays once.
    #[serde(default)]
    repeat: bool,
    /// A scene with no track goes over a track alone, and a track alone
    /// goes under a scene with no track, in place of a replacement.
    #[serde(default)]
    mix: bool,
    /// A `stream` scene shows black for the lead-in and at the stop.
    #[serde(default)]
    blackout: bool,
}

fn track_audio(library: &Library, id: &str) -> Result<(Audio, std::path::PathBuf), Failure> {
    let (dir, track) = library.track(id)?;
    let audio = Audio {
        path: Some(dir.join(&track.audio)),
        duration: track.duration,
        device: None,
    };
    Ok((audio, dir))
}

fn sound(library: &Library, track: Option<&str>, scene: &Scene) -> Result<(Audio, Music), Failure> {
    let Some(id) = track else {
        let duration = scene.duration.ok_or_else(|| {
            Failure::Invalid("duration: a scene with no track must give its duration".to_owned())
        })?;
        let audio = Audio {
            path: None,
            duration,
            device: None,
        };
        return Ok((audio, Music::silent(duration)));
    };
    let (audio, dir) = track_audio(library, id)?;
    let music = music_of(&read_music(&dir)?).map_err(Failure::Invalid)?;
    Ok((audio, music))
}

fn read(
    sources: &Sources,
    track: Option<&str>,
    scene: &str,
    blackout: bool,
) -> Result<Load, Failure> {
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
    let mut by_sku: BTreeMap<&str, Option<Arc<SceneLibrary>>> = BTreeMap::new();
    let scenes = devices
        .iter()
        .filter_map(|id| {
            let sku = skus.get(id)?;
            let library = by_sku
                .entry(sku)
                .or_insert_with(|| SceneLibrary::cached(sku, facts::device(sku)?).map(Arc::new))
                .clone()?;
            Some((id.to_string(), library))
        })
        .collect();
    Ok(Load {
        audio,
        music: Arc::new(music),
        plans: plans(&scene, &room, &skus),
        modules: library.modules()?,
        devices,
        scene,
        room,
        scenes,
        blackout,
        transition: if blackout {
            Duration::ZERO
        } else {
            Duration::from_millis(u64::from(sources.server.get().settings.transition_ms))
        },
    })
}

type Opened = Result<Box<dyn Session>, Refusal>;

fn open(
    sources: &Sources,
    body: LoadBody,
    target: &Target,
) -> Result<(Opened, Loaded, Arc<Player>), Failure> {
    let engine = sources.players.engine();
    let Some(scene) = body.scene else {
        let Some(id) = body.track else {
            return Err(Failure::Invalid("name a track, a scene or both".to_owned()));
        };
        let player = sources.players.of(target);
        let (mut audio, _) = track_audio(&sources.library, &id)?;
        audio.device = player.device();
        let loaded = Loaded {
            track: Some(id),
            scene: None,
            room: None,
            repeat: body.repeat,
        };
        return Ok((engine.listen(audio), loaded, player));
    };
    if body.repeat {
        return Err(Failure::Invalid(
            "a scene plays once: `repeat` takes a track alone".to_owned(),
        ));
    }
    let mut load = read(sources, body.track.as_deref(), &scene, body.blackout)?;
    let room = load.scene.room.clone();
    let player = sources.players.of_room(&room);
    load.audio.device = player.device();
    let session = engine.load(load);
    if session.is_ok() {
        let place = body.track.clone().map_or(Place::Free, Place::Track);
        sources.library.mark_played(&place, &scene);
    }
    let loaded = Loaded {
        track: body.track,
        scene: Some(scene),
        room: Some(room),
        repeat: false,
    };
    Ok((session, loaded, player))
}

/// Opens no output.
async fn load(
    State(sources): State<Sources>,
    Query(target): At,
    headers: HeaderMap,
    Json(body): Json<LoadBody>,
) -> Response {
    let shared = sources.clone();
    let mix = body.mix;
    let loaded = blocking(move || open(&shared, body, &target)).await;
    match loaded {
        Ok((Ok(session), loaded, player)) if mix => {
            Json(player.layer(session, loaded, client(&headers))).into_response()
        }
        Ok((Ok(session), loaded, player)) => {
            Json(player.load(session, loaded, client(&headers))).into_response()
        }
        Ok((Err(Refusal::Invalid(error)), ..)) => refuse(StatusCode::BAD_REQUEST, &error),
        Err(failure) => failure.into_response(),
    }
}

async fn play(State(sources): State<Sources>, Query(target): At, headers: HeaderMap) -> Response {
    answer(sources.players.of(&target).play(client(&headers)))
}

async fn pause(State(sources): State<Sources>, Query(target): At, headers: HeaderMap) -> Response {
    answer(sources.players.of(&target).pause(client(&headers)))
}

async fn stop(State(sources): State<Sources>, Query(target): At, headers: HeaderMap) -> Response {
    answer(sources.players.of(&target).stop(client(&headers)))
}

async fn lift(State(sources): State<Sources>, Query(target): At, headers: HeaderMap) -> Response {
    answer(sources.players.of(&target).lift(client(&headers)))
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Seek {
    t: f64,
}

async fn seek(
    State(sources): State<Sources>,
    Query(target): At,
    headers: HeaderMap,
    Json(body): Json<Seek>,
) -> Response {
    answer(sources.players.of(&target).seek(body.t, client(&headers)))
}

async fn scene(State(sources): State<Sources>, Json(scene): Json<Scene>) -> Response {
    let player = sources.players.of_room(&scene.room);
    let place = player.track().map_or(Place::Free, Place::Track);
    let library = Arc::clone(&sources.library);
    let fits = scene.clone();
    if let Err(failure) = blocking(move || library.fit_cues(&place, &fits)).await {
        return failure.into_response();
    }
    answer(player.scene(scene))
}

async fn output(
    State(sources): State<Sources>,
    Query(target): At,
    headers: HeaderMap,
    Json(change): Json<OutputChange>,
) -> Response {
    let player = sources.players.of(&target);
    Json(player.output(change, client(&headers))).into_response()
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct HoldsBody {
    /// `null` when no program runs.
    lights: Option<std::collections::BTreeMap<String, Hold>>,
    #[serde(default = "full")]
    level: u8,
}

const fn full() -> u8 {
    FULL
}

/// The answer comes when each light that left the scene closed its stream.
async fn holds(
    State(sources): State<Sources>,
    Query(target): At,
    Json(body): Json<HoldsBody>,
) -> Response {
    if !(1..=FULL).contains(&body.level) {
        return refuse(StatusCode::BAD_REQUEST, "`level` is out of 1 to 100");
    }
    let lights = body.lights.map(|lights| {
        lights
            .into_iter()
            .map(|(id, hold)| (govee_toolkit::DeviceId::new(id), hold))
            .collect()
    });
    let player = sources.players.of(&target);
    if let Some(closing) = player.set_holds(lights, body.level) {
        closing.await.ok();
    }
    Json(player.state()).into_response()
}

pub(crate) fn routes(sources: Sources) -> Router {
    Router::new()
        .route("/player", get(state))
        .route("/players", get(states))
        .route("/audio/outputs", get(super::players::outputs))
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
        .route("/player/holds", put(holds))
        .route("/player/ws", get(super::ws::upgrade))
        .with_state(sources)
}
