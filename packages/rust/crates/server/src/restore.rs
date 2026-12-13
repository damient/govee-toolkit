//! `/api/backup/restore`: put back the files and the work folder from before
//! the last import.

use std::io;
use std::path::Path;
use std::sync::Arc;

use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde_json::json;

use crate::backup::{Backup, Plan, folder, parse_config, settle, write};
use crate::storage::{self, Storage};
use crate::studio::Studio;
use crate::{events, refuse, store};

fn copies(storage: &Storage) -> [std::path::PathBuf; 11] {
    [
        storage.credentials(),
        storage.config.clone(),
        storage.studio(),
        storage.server(),
        storage.rooms(),
        storage.presets(),
        storage.stages(),
        storage.autopilot(),
        storage.dreamview(),
        storage.basic_scenes(),
        storage.pads(),
    ]
}

pub(crate) async fn restorable(State(backup): State<Arc<Backup>>) -> Response {
    let storage = match backup.admit() {
        Ok(storage) => storage,
        Err(answer) => return answer,
    };
    let files = copies(storage);
    let storage = storage.clone();
    let found = storage::blocking::<_, io::Error>(move || {
        let any = files.iter().any(|path| storage::bak(path).exists());
        Ok(any || folder::kept(&storage)?.is_some())
    });
    match found.await {
        Ok(restorable) => axum::Json(json!({ "restorable": restorable })).into_response(),
        Err(error) => refuse(StatusCode::INTERNAL_SERVER_ERROR, &error.to_string()),
    }
}

fn kept(storage: &Storage) -> io::Result<Option<Plan>> {
    let files = copies(storage)
        .iter()
        .any(|path| storage::bak(path).exists());
    if !files && folder::kept(storage)?.is_none() {
        return Ok(None);
    }
    let read = |path: &Path| storage::read(&storage::bak(path));
    let config = read(&storage.config)?;
    if let Some(text) = &config {
        parse_config(text).map_err(storage::invalid)?;
    }
    let mut studio = match read(&storage.studio())? {
        Some(text) => {
            let value = serde_json::from_str(&text).map_err(storage::invalid)?;
            Studio::from_value(value).map_err(storage::invalid)?
        }
        None => Studio::default(),
    };
    // A copy from server 0.3.0 or earlier holds `server` in `studio.json`.
    let old = studio.server.take();
    let server = store::read(&storage::bak(&storage.server()))?
        .or(old)
        .unwrap_or_default();
    Ok(Some(Plan {
        config,
        studio,
        server,
        credentials: read(&storage.credentials())?,
        rooms: store::read(&storage::bak(&storage.rooms()))?,
        presets: store::read(&storage::bak(&storage.presets()))?,
        stages: store::read(&storage::bak(&storage.stages()))?,
        autopilot: store::read(&storage::bak(&storage.autopilot()))?,
        dreamview: store::read(&storage::bak(&storage.dreamview()))?,
        basic_scenes: store::read(&storage::bak(&storage.basic_scenes()))?,
        pads: store::read(&storage::bak(&storage.pads()))?,
    }))
}

/// A file with no `.import.bak` copy did not exist, and goes.
pub(crate) async fn restore(State(backup): State<Arc<Backup>>) -> Response {
    let storage = match backup.admit() {
        Ok(storage) => storage.clone(),
        Err(answer) => return answer,
    };
    let shared = Arc::clone(&backup);
    let restored = storage::blocking::<_, io::Error>(move || {
        let Some(plan) = kept(&storage)? else {
            return Ok(None);
        };
        let share = plan.server.settings.share;
        write(&shared, &storage, plan, false)?;
        for path in copies(&storage) {
            storage::remove(&storage::bak(&path))?;
        }
        folder::undo(&storage)?;
        Ok(Some(share))
    })
    .await;
    match restored {
        Ok(Some(share)) => {
            settle(&backup, share).await;
            let answer = axum::Json(json!({ "restored": true })).into_response();
            events::changed(answer, vec!["all"])
        }
        Ok(None) => refuse(StatusCode::CONFLICT, "there is no import to undo"),
        Err(error) => refuse(StatusCode::INTERNAL_SERVER_ERROR, &error.to_string()),
    }
}
