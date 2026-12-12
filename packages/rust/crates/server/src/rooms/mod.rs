//! `rooms.json` and `/api/rooms`. A room can be empty, and a device can be in
//! more than one room. The server keeps the file so that every client reads
//! the same rooms.

use std::io;
use std::sync::Arc;

use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::get as read;
use axum::{Extension, Json, Router};
use govee_toolkit::DeviceId;
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::store::{Checked, JsonStore, NAME_MAX, last_id, version};
use crate::{events, refuse, stages, storage};

mod delete;

pub(crate) use delete::Links;

pub(crate) const VERSION: &str = "0.1.0";

/// The longest id of an audio output, in bytes.
const AUDIO_MAX: usize = 512;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Rooms {
    version: String,
    rooms: Vec<Room>,
}

impl Default for Rooms {
    fn default() -> Self {
        Self {
            version: VERSION.to_owned(),
            rooms: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Room {
    /// Kept across a rename.
    #[serde(default)]
    id: String,
    name: String,
    #[serde(default)]
    devices: Vec<DeviceId>,
    /// The id of the audio output of the room. `None`: the default output,
    /// which the rooms with no output of their own share.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    audio: Option<String>,
}

impl Checked for Rooms {
    fn checked(self) -> Result<Self, String> {
        version(&self.version, VERSION, "rooms")?;
        if self.rooms.iter().any(|room| room.id.is_empty()) {
            return Err("the rooms are not valid: a room has no id".to_owned());
        }
        Ok(Self {
            rooms: valid(self.rooms)?,
            ..Self::default()
        })
    }
}

impl Rooms {
    pub(crate) fn ids(&self) -> Vec<String> {
        self.rooms.iter().map(|room| room.id.clone()).collect()
    }

    pub(crate) fn devices(&self, id: &str) -> Option<Vec<DeviceId>> {
        let room = self.rooms.iter().find(|room| room.id == id)?;
        Some(room.devices.clone())
    }

    /// The audio output of the room. `None` for the default output and for
    /// an unknown room.
    pub(crate) fn audio(&self, id: &str) -> Option<String> {
        let room = self.rooms.iter().find(|room| room.id == id)?;
        room.audio.clone()
    }

    fn forget(&mut self, ids: &[DeviceId]) {
        for room in &mut self.rooms {
            room.devices.retain(|id| !ids.contains(id));
        }
    }
}

fn valid(rooms: Vec<Room>) -> Result<Vec<Room>, String> {
    let mut next = last_id(rooms.iter().map(|room| room.id.as_str()), "room-");
    let mut out: Vec<Room> = Vec::with_capacity(rooms.len());
    for room in rooms {
        let name = room.name.trim().to_owned();
        if name.is_empty() {
            return Err("a room has no name".to_owned());
        }
        if name.chars().count() > NAME_MAX {
            return Err(format!("a room name is longer than {NAME_MAX} characters"));
        }
        if out.iter().any(|kept| kept.name.eq_ignore_ascii_case(&name)) {
            return Err(format!("two rooms have the name `{name}`"));
        }
        let mut id = room.id.trim().to_owned();
        if id.is_empty() {
            next += 1;
            id = format!("room-{next}");
        }
        if out.iter().any(|kept| kept.id == id) {
            return Err(format!("two rooms have the id `{id}`"));
        }
        let mut devices: Vec<DeviceId> = Vec::with_capacity(room.devices.len());
        for device in room.devices {
            if device.as_str().is_empty() {
                return Err(format!("`{name}` lists a blank device ID"));
            }
            if devices.contains(&device) {
                return Err(format!("`{name}` lists {device} twice"));
            }
            devices.push(device);
        }
        let audio = room.audio.map(|audio| audio.trim().to_owned());
        if audio
            .as_ref()
            .is_some_and(|audio| audio.is_empty() || audio.len() > AUDIO_MAX)
        {
            return Err(format!("the audio output of `{name}` is not valid"));
        }
        out.push(Room {
            id,
            name,
            devices,
            audio,
        });
    }
    Ok(out)
}

pub(crate) type Store = JsonStore<Rooms>;

impl Store {
    /// Answers `true` when a room listed one of `ids`.
    pub(crate) fn forget(&self, ids: &[DeviceId]) -> io::Result<bool> {
        Ok(self.changed(|rooms| rooms.forget(ids))?.is_some())
    }
}

fn answer(rooms: &Rooms) -> Response {
    Json(json!({ "rooms": rooms.rooms })).into_response()
}

pub(crate) async fn get(State(store): State<Arc<Store>>) -> Response {
    answer(&store.get())
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Put {
    rooms: Vec<Room>,
}

/// A room that goes takes its layout of `stages.json` with it.
pub(crate) async fn put(
    State(store): State<Arc<Store>>,
    Extension(layouts): Extension<Arc<stages::Store>>,
    Json(body): Json<Put>,
) -> Response {
    let rooms = match valid(body.rooms) {
        Ok(rooms) => Rooms {
            rooms,
            ..Rooms::default()
        },
        Err(error) => return refuse(StatusCode::BAD_REQUEST, &error),
    };
    if rooms == *store.get() {
        return answer(&rooms);
    }
    let kept = rooms.clone();
    let saved = storage::blocking(move || {
        let ids = kept.ids();
        store.set(Some(kept), false)?;
        layouts.keep_rooms(&ids)
    });
    match saved.await {
        Ok(false) => events::changed(answer(&rooms), vec!["rooms"]),
        Ok(true) => events::changed(answer(&rooms), vec!["rooms", "stages"]),
        Err(e) => refuse(StatusCode::INTERNAL_SERVER_ERROR, &e.to_string()),
    }
}

pub(crate) fn routes(links: Arc<Links>) -> Router {
    Router::new()
        .route("/rooms", read(get).put(put))
        .layer(Extension(Arc::clone(&links.stages)))
        .with_state(Arc::clone(&links.rooms))
        .merge(
            Router::new()
                .route("/rooms/{room}", axum::routing::delete(delete::delete))
                .route("/rooms/{room}/links", read(delete::links))
                .with_state(links),
        )
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::indexing_slicing)]

    use super::*;

    fn room(id: &str, name: &str, devices: &[&str]) -> Room {
        Room {
            id: id.to_owned(),
            name: name.to_owned(),
            devices: devices.iter().map(DeviceId::new).collect(),
            audio: None,
        }
    }

    #[test]
    fn a_new_room_gets_a_number_above_the_others() {
        let rooms = valid(vec![
            room("room-4", "Kitchen", &[]),
            room("", " Desk ", &["AA"]),
        ])
        .unwrap();
        assert_eq!(rooms[1].id, "room-5");
        assert_eq!(rooms[1].name, "Desk");
    }

    #[test]
    fn a_device_can_be_in_two_rooms_but_not_twice_in_one() {
        assert!(valid(vec![room("", "A", &["AA"]), room("", "B", &["AA"])]).is_ok());
        assert!(valid(vec![room("", "A", &["AA", "aa"])]).is_err());
    }

    #[test]
    fn a_blank_long_or_shared_name_is_refused() {
        assert!(valid(vec![room("", " ", &[])]).is_err());
        assert!(valid(vec![room("", &"x".repeat(65), &[])]).is_err());
        assert!(valid(vec![room("", "Desk", &[]), room("", "desk", &[])]).is_err());
        assert!(valid(vec![room("r", "A", &[]), room("r", "B", &[])]).is_err());
    }

    #[test]
    fn forget_removes_a_device_from_every_room() {
        let mut rooms = Rooms {
            rooms: vec![
                room("room-1", "A", &["AA", "BB"]),
                room("room-2", "B", &["aa"]),
            ],
            ..Rooms::default()
        };
        rooms.forget(&[DeviceId::new("aa")]);
        assert_eq!(rooms.rooms[0].devices, [DeviceId::new("BB")]);
        assert_eq!(rooms.rooms[1].devices, Vec::<DeviceId>::new());
        let before = rooms.clone();
        rooms.forget(&[DeviceId::new("CC")]);
        assert_eq!(rooms, before);
    }

    #[test]
    fn another_version_is_refused() {
        let rooms = Rooms {
            version: "9.0.0".to_owned(),
            rooms: Vec::new(),
        };
        assert!(rooms.checked().is_err());
    }
}
