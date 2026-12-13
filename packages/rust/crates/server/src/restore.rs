//! `/api/backup/restore`: put back the files and the work folder from before
//! the last import.

use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde_json::json;

use crate::backup::{Backup, PARTS, Plan, content, folder, parse_config, settle, write};
use crate::storage::{self, Storage};
use crate::studio::Studio;
use crate::{events, refuse, store};

fn copies(backup: &Backup, storage: &Storage) -> Vec<PathBuf> {
    let parts = PARTS
        .iter()
        .filter_map(|part| part.path(backup).map(Path::to_path_buf));
    [
        storage.credentials(),
        storage.config.clone(),
        storage.studio(),
        storage.server(),
    ]
    .into_iter()
    .chain(parts)
    .collect()
}

pub(crate) async fn restorable(State(backup): State<Arc<Backup>>) -> Response {
    let storage = match backup.admit() {
        Ok(storage) => storage,
        Err(answer) => return answer,
    };
    let storage = storage.clone();
    let shared = Arc::clone(&backup);
    let found = storage::blocking::<_, io::Error>(move || anything_kept(&shared, &storage));
    match found.await {
        Ok(restorable) => axum::Json(json!({ "restorable": restorable })).into_response(),
        Err(error) => refuse(StatusCode::INTERNAL_SERVER_ERROR, &error.to_string()),
    }
}

fn anything_kept(backup: &Backup, storage: &Storage) -> io::Result<bool> {
    let any = copies(backup, storage)
        .iter()
        .any(|path| storage::bak(path).exists());
    Ok(any || folder::kept(storage)?.is_some())
}

fn kept(backup: &Backup, storage: &Storage) -> io::Result<Option<Plan>> {
    if !anything_kept(backup, storage)? {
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
        content: content::ALL.to_vec(),
        config,
        studio,
        server,
        credentials: read(&storage.credentials())?,
        parts: PARTS
            .iter()
            .map(|part| part.kept(backup))
            .collect::<io::Result<_>>()?,
    }))
}

/// A copy of every file, also of the files that the import keeps: a restore
/// writes every group.
pub(crate) fn keep(backup: &Backup, storage: &Storage) -> io::Result<()> {
    copies(backup, storage)
        .iter()
        .try_for_each(|path| storage::keep(path))
}

/// A file with no `.import.bak` copy did not exist, and goes.
pub(crate) async fn restore(State(backup): State<Arc<Backup>>) -> Response {
    let storage = match backup.admit() {
        Ok(storage) => storage.clone(),
        Err(answer) => return answer,
    };
    let shared = Arc::clone(&backup);
    let restored = storage::blocking::<_, io::Error>(move || {
        let Some(plan) = kept(&shared, &storage)? else {
            return Ok(None);
        };
        let share = plan.server.settings.share;
        write(&shared, &storage, plan)?;
        for path in copies(&shared, &storage) {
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
