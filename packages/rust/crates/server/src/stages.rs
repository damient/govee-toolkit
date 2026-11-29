//! `stages.json` and `/api/stages`: the 3D layout of each room. An entry
//! goes when its room leaves `rooms.json`.

use std::io;
use std::sync::Arc;

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::{Extension, Json};
use serde_json::json;

use crate::model::{STAGES_VERSION, Stage, Stages};
use crate::store::{Checked, JsonStore};
use crate::{events, refuse, rooms, storage};

impl Checked for Stages {
    fn checked(self) -> Result<Self, String> {
        if self.version != STAGES_VERSION {
            return Err(format!(
                "the layouts have the version {}, which this server does not read: update govee-server",
                self.version
            ));
        }
        for (i, stage) in self.stages.iter().enumerate() {
            if stage.room.is_empty() {
                return Err("a layout names no room".to_owned());
            }
            if self.stages.iter().take(i).any(|s| s.room == stage.room) {
                return Err(format!("two layouts have the room `{}`", stage.room));
            }
            stage
                .check()
                .map_err(|e| format!("the layout of `{}`: {e}", stage.room))?;
        }
        Ok(self)
    }
}

pub(crate) type Store = JsonStore<Stages>;

impl Store {
    /// Removes the layout of each room that `rooms` does not hold.
    pub(crate) fn keep_rooms(&self, rooms: &[String]) -> io::Result<bool> {
        let changed = self.try_update(|stages| {
            stages.stages.retain(|stage| rooms.contains(&stage.room));
            Ok::<_, io::Error>(())
        })?;
        Ok(changed.is_some())
    }
}

fn answer(stages: &Stages) -> Response {
    Json(json!({ "stages": stages.stages })).into_response()
}

pub(crate) async fn get(State(store): State<Arc<Store>>) -> Response {
    answer(&store.get())
}

pub(crate) async fn put(
    State(store): State<Arc<Store>>,
    Extension(rooms): Extension<Arc<rooms::Store>>,
    Path(room): Path<String>,
    Json(mut stage): Json<Stage>,
) -> Response {
    if !rooms.get().ids().contains(&room) {
        return refuse(StatusCode::NOT_FOUND, "there is no room with this id");
    }
    if !stage.room.is_empty() && stage.room != room {
        return refuse(StatusCode::BAD_REQUEST, "`room` does not match the path");
    }
    stage.room.clone_from(&room);
    if let Err(error) = stage.check() {
        return refuse(StatusCode::BAD_REQUEST, &error);
    }
    let saved = storage::blocking(move || {
        let changed = store.try_update(|stages| {
            match stages.stages.iter_mut().find(|s| s.room == room) {
                Some(kept) => *kept = stage,
                None => stages.stages.push(stage),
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
    if !store.get().stages.iter().any(|s| s.room == room) {
        return refuse(StatusCode::NOT_FOUND, "this room has no layout");
    }
    let saved =
        storage::blocking(move || store.update(|stages| stages.stages.retain(|s| s.room != room)));
    match saved.await {
        Ok(stages) => events::changed(answer(&stages), vec!["stages"]),
        Err(e) => refuse(StatusCode::INTERNAL_SERVER_ERROR, &e.to_string()),
    }
}

pub(crate) fn routes(stages: Arc<Store>, rooms: Arc<rooms::Store>) -> axum::Router {
    use axum::routing;
    axum::Router::new()
        .route("/stages", routing::get(get))
        .route("/stages/{room}", routing::put(put).delete(remove))
        .layer(Extension(rooms))
        .with_state(stages)
}
