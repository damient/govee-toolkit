//! `DELETE /api/rooms/{id}` and `GET /api/rooms/{id}/links`. A room goes with
//! what names it: its layout, its Stage scenes, the basic scenes that Home
//! saved from it, its Autopilot programs, and the pads of those scenes. Its
//! lights stay.

use std::io;
use std::sync::Arc;

use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde_json::{Value, json};

use super::Store;
use crate::autopilot::Autopilot;
use crate::library::{Failure, Library, Place};
use crate::pads::{self, Gone};
use crate::player::Players;
use crate::store::{Entry, Refusal};
use crate::{basic_scenes, events, refuse, stages, storage};

#[derive(Debug)]
pub(crate) struct Links {
    pub(crate) rooms: Arc<Store>,
    pub(crate) stages: Arc<stages::Store>,
    pub(crate) library: Arc<Library>,
    pub(crate) players: Arc<Players>,
    pub(crate) autopilot: Arc<Autopilot>,
    pub(crate) basic: Arc<basic_scenes::Store>,
    pub(crate) pads: Arc<pads::Store>,
}

struct Found {
    scenes: Vec<(Place, String)>,
    gone: Gone,
    programs: usize,
    pads: usize,
}

impl Found {
    fn counts(&self) -> Value {
        json!({ "scenes": self.scenes.len(), "basic_scenes": self.gone.basic.len(),
            "programs": self.programs, "pads": self.pads })
    }
}

fn find(links: &Links, room: &str) -> Result<Found, Failure> {
    let scenes = links.library.room_scenes(room)?;
    let stage = scenes.iter().map(|(place, id)| (track(place), id.clone()));
    let gone = Gone {
        stage: stage.collect(),
        basic: links.basic.get().of_room(room),
    };
    Ok(Found {
        pads: links.pads.get().linked(&gone),
        programs: links.autopilot.programs_of(room),
        scenes,
        gone,
    })
}

fn track(place: &Place) -> Option<String> {
    match place {
        Place::Track(track) => Some(track.clone()),
        Place::Free => None,
    }
}

fn failed(Refusal(_, error): Refusal) -> Failure {
    Failure::Io(io::Error::other(error))
}

/// The room goes last: after a failure, a new try finds what is left.
fn remove(links: &Links, room: &str, found: &Found) -> Result<(), Failure> {
    for (place, id) in &found.scenes {
        links.library.discard_scene(place, id)?;
    }
    let gone = &found.gone;
    links
        .pads
        .edit(|grids| {
            pads::unlink(grids, gone);
            Ok(())
        })
        .map_err(failed)?;
    links
        .basic
        .edit(|scenes| {
            scenes.retain(|scene| !gone.basic.iter().any(|id| id == scene.id()));
            Ok(())
        })
        .map_err(failed)?;
    let kept = links
        .rooms
        .update(|rooms| rooms.rooms.retain(|r| r.id != room))?;
    links.stages.keep_rooms(&kept.ids())?;
    Ok(())
}

fn missing(links: &Links, room: &str) -> Option<Response> {
    let known = links.rooms.get().rooms.iter().any(|r| r.id == room);
    (!known).then(|| refuse(StatusCode::NOT_FOUND, "there is no room with this id"))
}

/// The number of each item that a delete of the room takes with it.
pub(crate) async fn links(State(links): State<Arc<Links>>, Path(room): Path<String>) -> Response {
    if let Some(refused) = missing(&links, &room) {
        return refused;
    }
    match storage::blocking(move || find(&links, &room)).await {
        Ok(found) => Json(found.counts()).into_response(),
        Err(failure) => failure.into_response(),
    }
}

/// Stops the program and the scene of the room that run, then deletes the
/// room and what names it. Answers the numbers of [`links`].
pub(crate) async fn delete(State(links): State<Arc<Links>>, Path(room): Path<String>) -> Response {
    if let Some(refused) = missing(&links, &room) {
        return refused;
    }
    let (shared, id) = (Arc::clone(&links), room.clone());
    let found = match storage::blocking(move || find(&shared, &id)).await {
        Ok(found) => found,
        Err(failure) => return failure.into_response(),
    };
    if let Err(Refusal(status, error)) = links.autopilot.forget_room(&room).await {
        return refuse(status, &error);
    }
    links.players.eject(&room);
    let counts = found.counts();
    let id = room.clone();
    if let Err(failure) = storage::blocking(move || remove(&links, &id, &found)).await {
        return failure.into_response();
    }
    let answer = Json(json!({ "deleted": room, "with": counts })).into_response();
    let areas = vec![
        "rooms",
        "stages",
        "library",
        "basic-scenes",
        "pads",
        "autopilot",
    ];
    events::changed(answer, areas)
}
