//! `stages.json` and `/api/stages`: the 3D layout of each room. An entry
//! goes when its room leaves `rooms.json`.

use std::io;
use std::sync::Arc;

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::{Extension, Json};
use govee_toolkit_stage::{RoomPixels, Stage, StagesFile};
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::store::{Checked, JsonStore};
use crate::work::Folder;
use crate::{events, facts, refuse, rooms, storage};

pub(crate) const VERSION: &str = "0.1.0";

/// The content of `stages.json`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub(crate) struct Layouts(pub(crate) StagesFile);

impl Default for Layouts {
    fn default() -> Self {
        Self(StagesFile {
            version: VERSION.to_owned(),
            stages: Vec::new(),
        })
    }
}

impl Layouts {
    pub(crate) fn stage(&self, room: &str) -> Option<&Stage> {
        self.0.stage(room)
    }
}

impl Checked for Layouts {
    fn checked(self) -> Result<Self, String> {
        if self.0.version != VERSION {
            return Err(format!(
                "the layouts have the version {}, which this server does not read: update govee-server",
                self.0.version
            ));
        }
        self.0.check().map_err(|e| e.to_string())?;
        Ok(self)
    }
}

pub(crate) type Store = JsonStore<Layouts>;

impl Store {
    /// Removes the layout of each room that `rooms` does not hold.
    pub(crate) fn keep_rooms(&self, rooms: &[String]) -> io::Result<bool> {
        let changed = self.try_update(|stages| {
            stages.0.stages.retain(|stage| rooms.contains(&stage.room));
            Ok::<_, io::Error>(())
        })?;
        Ok(changed.is_some())
    }
}

fn answer(stages: &Layouts) -> Response {
    Json(json!({ "stages": stages.0.stages })).into_response()
}

pub(crate) async fn get(State(store): State<Arc<Store>>) -> Response {
    answer(&store.get())
}

pub(crate) async fn put(
    State(store): State<Arc<Store>>,
    Extension(rooms): Extension<Arc<rooms::Store>>,
    Path(room): Path<String>,
    Json(mut body): Json<serde_json::Value>,
) -> Response {
    if !rooms.get().ids().contains(&room) {
        return refuse(StatusCode::NOT_FOUND, "there is no room with this id");
    }
    let Some(fields) = body.as_object_mut() else {
        return refuse(StatusCode::BAD_REQUEST, "expected an object");
    };
    if fields
        .get("room")
        .is_some_and(|named| *named != json!(room))
    {
        return refuse(StatusCode::BAD_REQUEST, "`room` does not match the path");
    }
    fields.insert("room".to_owned(), json!(room));
    let stage: Stage = match serde_json::from_value(body) {
        Ok(stage) => stage,
        Err(error) => return refuse(StatusCode::BAD_REQUEST, &error.to_string()),
    };
    if let Err(error) = stage.check() {
        return refuse(StatusCode::BAD_REQUEST, &error.to_string());
    }
    let saved = storage::blocking(move || {
        let changed = store.try_update(|stages| {
            match stages.0.stages.iter_mut().find(|s| s.room == room) {
                Some(kept) => *kept = stage,
                None => stages.0.stages.push(stage),
            }
            Ok::<_, io::Error>(())
        })?;
        Ok((changed.is_some(), store.get()))
    });
    match saved.await {
        Ok((true, stages)) => events::changed(answer(&stages), vec!["stages"]),
        Ok((false, stages)) => answer(&stages),
        Err(e) => refuse(StatusCode::INTERNAL_SERVER_ERROR, &e.to_string()),
    }
}

pub(crate) async fn remove(State(store): State<Arc<Store>>, Path(room): Path<String>) -> Response {
    if store.get().stage(&room).is_none() {
        return refuse(StatusCode::NOT_FOUND, "this room has no layout");
    }
    let saved = storage::blocking(move || {
        store.update(|stages| stages.0.stages.retain(|s| s.room != room))
    });
    match saved.await {
        Ok(stages) => events::changed(answer(&stages), vec!["stages"]),
        Err(e) => refuse(StatusCode::INTERNAL_SERVER_ERROR, &e.to_string()),
    }
}

/// The pixels of the room, as the engine sees them: `{ "pixels": [...] }`.
/// A light with no placement has none.
pub(crate) async fn pixels(
    State(store): State<Arc<Store>>,
    Extension(rooms): Extension<Arc<rooms::Store>>,
    Extension(folder): Extension<Arc<Folder>>,
    Path(room): Path<String>,
) -> Response {
    let Some(devices) = rooms.get().devices(&room) else {
        return refuse(StatusCode::NOT_FOUND, "there is no room with this id");
    };
    let Some(stage) = store.get().stage(&room).cloned() else {
        return refuse(StatusCode::NOT_FOUND, "this room has no layout");
    };
    let built = storage::blocking(move || {
        let lights = facts::room(&devices, &facts::skus(folder.storage()));
        let room = RoomPixels::build(&stage, &lights);
        Ok(json!({ "pixels": room.records() }))
    });
    match built.await {
        Ok(body) => Json(body).into_response(),
        Err(e) => refuse(StatusCode::INTERNAL_SERVER_ERROR, &e.to_string()),
    }
}

pub(crate) fn routes(
    stages: Arc<Store>,
    rooms: Arc<rooms::Store>,
    folder: Arc<Folder>,
) -> axum::Router {
    use axum::routing;
    axum::Router::new()
        .route("/stages", routing::get(get))
        .route("/stages/{room}", routing::put(put).delete(remove))
        .route("/stages/{room}/pixels", routing::get(pixels))
        .layer(Extension(rooms))
        .layer(Extension(folder))
        .with_state(stages)
}
