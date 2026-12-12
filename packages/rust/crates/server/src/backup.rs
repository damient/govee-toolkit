//! `/api/backup`. The document can carry the API key, so only a client on
//! this machine can export or import it.

use std::collections::BTreeMap;
use std::io;
use std::path::Path;
use std::sync::Arc;

use axum::Extension;
use axum::body::Bytes;
use axum::extract::State;
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use govee_toolkit::config::{CloudConfig, KEY_ENV};
use govee_toolkit::{Config, Env};
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::devices::Sdk;
use crate::presets::{self, Presets};
use crate::rooms::{self, Rooms};
use crate::server::{self, Server};
use crate::share::{Local, Share};
use crate::stages::Layouts;
use crate::storage::{self, Storage};
use crate::store::Checked;
use crate::studio::{Store, Studio};
use crate::{compat, dreamview, events, refuse, stages};

const FORMAT: &str = "govee-toolkit-backup";
/// The parse error names fields that a user does not know.
const NOT_A_BACKUP: &str = "this file is not a backup of govee-toolkit";
#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Document<Server = serde_json::Value, Part = serde_json::Value> {
    format: String,
    #[serde(default)]
    server: Server,
    #[serde(default)]
    studio: Part,
    /// The text of the configuration file, comments included.
    config: Option<String>,
    credentials: Option<BTreeMap<String, String>>,
    /// The content of `rooms.json`. A backup with no `rooms` holds no room.
    #[serde(default)]
    rooms: Option<Rooms>,
    /// The content of `presets.json`. A backup without it holds no preset.
    #[serde(default)]
    presets: Option<Presets>,
    /// A backup without it holds no layout.
    #[serde(default)]
    stages: Option<Layouts>,
    /// The programs of `autopilot.json`. A backup without it holds none.
    #[serde(default)]
    autopilot: Option<crate::autopilot::File>,
    /// The content of `dreamview.json`. A backup without it holds the
    /// defaults.
    #[serde(default)]
    dreamview: Option<dreamview::Settings>,
}

#[derive(Debug)]
pub(crate) struct Backup {
    pub(crate) storage: Option<Storage>,
    pub(crate) store: Arc<Store>,
    pub(crate) server: Arc<server::Store>,
    pub(crate) share: Arc<Share>,
    pub(crate) sdk: Arc<Sdk>,
    pub(crate) rooms: Arc<rooms::Store>,
    pub(crate) stages: Arc<stages::Store>,
    pub(crate) presets: Arc<presets::Store>,
    pub(crate) remote: Arc<crate::remote::Remote>,
    pub(crate) autopilot: Arc<crate::autopilot::Store>,
    pub(crate) dreamview: Arc<dreamview::Store>,
}

impl Backup {
    pub(crate) fn admit(&self, local: Local) -> Result<&Storage, (StatusCode, &'static str)> {
        if !local.0 {
            return Err((
                StatusCode::FORBIDDEN,
                "only this computer can export or import",
            ));
        }
        self.storage
            .as_ref()
            .ok_or((StatusCode::NOT_FOUND, "this server keeps no files"))
    }
}

pub(crate) fn parse_config(text: &str) -> Result<Config, String> {
    serde_norway::from_str(text).map_err(|e| format!("the configuration file is not valid: {e}"))
}

fn key(storage: &Storage, config: Option<&str>) -> Result<Option<String>, String> {
    let env = storage.env().map_err(|e| e.to_string())?;
    let cloud = match config {
        Some(text) => parse_config(text)?.cloud,
        None => CloudConfig::default(),
    };
    cloud.key(&env).map_err(|e| e.to_string())
}

pub(crate) async fn export(
    State(backup): State<Arc<Backup>>,
    Extension(local): Extension<Local>,
) -> Response {
    let storage = match backup.admit(local) {
        Ok(storage) => storage,
        Err((status, error)) => return refuse(status, error),
    };
    let storage = storage.clone();
    let shared = Arc::clone(&backup);
    let document = storage::blocking(move || {
        let config = storage::read(&storage.config)?;
        let key = key(&storage, config.as_deref()).map_err(storage::invalid)?;
        let backup = shared;
        let settings = backup.store.get();
        let document = Document {
            format: FORMAT.to_owned(),
            server: Server::clone(&backup.server.get()),
            studio: settings.studio.clone(),
            config,
            credentials: key.map(|key| BTreeMap::from([(KEY_ENV.to_owned(), key)])),
            rooms: Some(Rooms::clone(&backup.rooms.get())),
            presets: Some(Presets::clone(&backup.presets.get())),
            stages: Some(Layouts::clone(&backup.stages.get())),
            autopilot: Some(backup.autopilot.get().programs_only()),
            dreamview: Some(dreamview::Settings::clone(&backup.dreamview.get())),
        };
        serde_json::to_string_pretty(&document).map_err(storage::invalid)
    })
    .await;
    match document {
        Ok(text) => (
            [
                (header::CONTENT_TYPE, "application/json"),
                // A name here wins over the local date that Studio gives.
                (header::CONTENT_DISPOSITION, "attachment"),
                (header::CACHE_CONTROL, "no-store"),
            ],
            text,
        )
            .into_response(),
        Err(error) => refuse(StatusCode::INTERNAL_SERVER_ERROR, &error.to_string()),
    }
}

#[derive(Debug)]
pub(crate) struct Plan {
    pub(crate) config: Option<String>,
    pub(crate) studio: Studio,
    pub(crate) server: Server,
    pub(crate) credentials: Option<String>,
    pub(crate) rooms: Option<Rooms>,
    pub(crate) presets: Option<Presets>,
    pub(crate) stages: Option<Layouts>,
    pub(crate) autopilot: Option<crate::autopilot::File>,
    pub(crate) dreamview: Option<dreamview::Settings>,
}

fn validate(body: &[u8], credentials: &Path) -> Result<Plan, String> {
    let value: serde_json::Value =
        serde_json::from_slice(body).map_err(|_| NOT_A_BACKUP.to_owned())?;
    if value.get("format").and_then(serde_json::Value::as_str) != Some(FORMAT) {
        return Err(NOT_A_BACKUP.to_owned());
    }
    // Before the strict parse: a newer server can write keys that this one
    // does not know, and the user must read "update", not "not a backup".
    let mut parts = serde_json::Map::new();
    for key in ["server", "studio"] {
        if let Some(part) = value.get(key) {
            parts.insert(key.to_owned(), part.clone());
        }
    }
    let mut studio = Studio::from_value(serde_json::Value::Object(parts))?;
    let server = studio.server.take().unwrap_or_default();
    let newer = value
        .pointer("/server/version")
        .and_then(serde_json::Value::as_str)
        .filter(|server| compat::newer_server(server))
        .map(str::to_owned);
    let document: Document = serde_json::from_value(value).map_err(|_| match newer {
        Some(newer) => compat::refusal(crate::studio::VERSION, Some(&newer)),
        None => NOT_A_BACKUP.to_owned(),
    })?;
    if let Some(text) = &document.config {
        parse_config(text)?;
    }
    let credentials = match document.credentials {
        Some(vars) if !vars.is_empty() => {
            let vars = vars
                .iter()
                .map(|(name, value)| (name.as_str(), value.as_str()));
            Some(Env::file_text(credentials, vars).map_err(|e| e.to_string())?)
        }
        _ => None,
    };
    let rooms = document.rooms.map(Rooms::checked).transpose()?;
    let presets = document.presets.map(Presets::checked).transpose()?;
    let stages = document.stages.map(Layouts::checked).transpose()?;
    let autopilot = document
        .autopilot
        .map(|file| file.programs_only().checked())
        .transpose()?;
    let dreamview = document
        .dreamview
        .map(dreamview::Settings::checked)
        .transpose()?;
    Ok(Plan {
        config: document.config,
        studio,
        server,
        credentials,
        rooms,
        presets,
        stages,
        autopilot,
        dreamview,
    })
}

pub(crate) fn write(backup: &Backup, storage: &Storage, plan: Plan, keep: bool) -> io::Result<()> {
    storage::put(
        &storage.credentials(),
        plan.credentials.as_deref(),
        true,
        keep,
    )?;
    storage::put(&storage.config, plan.config.as_deref(), false, keep)?;
    backup.rooms.set(plan.rooms, keep)?;
    backup.presets.set(plan.presets, keep)?;
    backup.stages.set(plan.stages, keep)?;
    backup.autopilot.set(plan.autopilot, keep)?;
    backup.dreamview.set(plan.dreamview, keep)?;
    backup.stages.keep_rooms(&backup.rooms.get().ids())?;
    backup.server.set(Some(plan.server), keep)?;
    backup.store.set(Some(plan.studio), keep)
}

pub(crate) fn routes(backup: Arc<Backup>) -> axum::Router {
    use axum::routing::{get, post};
    axum::Router::new()
        .route("/backup", get(export).post(import))
        .route(
            "/backup/restore",
            get(crate::restore::restorable).post(crate::restore::restore),
        )
        .route("/reset", post(crate::reset::reset))
        .with_state(backup)
}

pub(crate) async fn settle(backup: &Backup, share: bool) {
    // As at start: a network address that is not available leaves sharing off.
    let _ = backup.share.apply(share);
    backup.remote.restart();
    backup.sdk.reload().await;
}

/// Nothing is written unless the whole document is valid.
pub(crate) async fn import(
    State(backup): State<Arc<Backup>>,
    Extension(local): Extension<Local>,
    body: Bytes,
) -> Response {
    let storage = match backup.admit(local) {
        Ok(storage) => storage,
        Err((status, error)) => return refuse(status, error),
    };
    let plan = match validate(&body, &storage.credentials()) {
        Ok(plan) => plan,
        Err(error) => return refuse(StatusCode::BAD_REQUEST, &error),
    };
    let share = plan.server.settings.share;
    let (shared, storage) = (Arc::clone(&backup), storage.clone());
    let written = storage::blocking(move || write(&shared, &storage, plan, true)).await;
    if let Err(error) = written {
        return refuse(StatusCode::INTERNAL_SERVER_ERROR, &error.to_string());
    }
    settle(&backup, share).await;
    events::changed(
        axum::Json(json!({ "imported": true })).into_response(),
        vec!["all"],
    )
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    fn validate_doc(body: &[u8]) -> Result<Plan, String> {
        validate(body, Path::new("credentials.env"))
    }

    fn document(credentials: &serde_json::Value) -> Vec<u8> {
        json!({
            "format": FORMAT,
            "server": { "version": "0.1.0" },
            "studio": { "version": "0.1.0" },
            "config": null,
            "credentials": credentials,
        })
        .to_string()
        .into_bytes()
    }

    #[test]
    fn only_a_client_on_this_machine_can_export_or_import() {
        let server = Arc::new(server::Store::default());
        let backup = Backup {
            storage: Some(Storage::in_dir(std::env::temp_dir())),
            share: Arc::new(Share::new(None, Arc::clone(&server))),
            store: Arc::new(Store::default()),
            sdk: Arc::new(Sdk::default()),
            rooms: Arc::new(rooms::Store::default()),
            stages: Arc::new(stages::Store::default()),
            presets: Arc::new(presets::Store::default()),
            autopilot: Arc::new(crate::autopilot::Store::default()),
            dreamview: Arc::new(dreamview::Store::default()),
            remote: Arc::new(crate::remote::Remote::new(
                Arc::clone(&server),
                crate::events::Events::new(),
                false,
            )),
            server,
        };
        assert_eq!(
            backup.admit(Local(false)).unwrap_err().0,
            StatusCode::FORBIDDEN
        );
        assert!(backup.admit(Local(true)).is_ok());
    }

    #[test]
    fn the_server_part_of_a_backup_goes_to_server_json() {
        let body = json!({
            "format": FORMAT,
            "server": { "version": "0.3.0", "settings": { "share": true, "wifi": { "network": "home", "password": "secret" } } },
            "studio": { "version": "0.1.0" },
            "config": null,
            "credentials": null,
        });
        let plan = validate_doc(body.to_string().as_bytes()).unwrap();
        assert!(plan.server.settings.share);
        assert_eq!(plan.server.settings.wifi.unwrap().network, "home");
        assert!(plan.studio.server.is_none());
    }

    #[test]
    fn a_credential_is_written_between_single_quotes() {
        let plan = validate_doc(&document(&json!({ "GOVEE_API_KEY": "a-key" }))).unwrap();
        let text = plan.credentials.unwrap();
        assert!(text.ends_with("GOVEE_API_KEY='a-key'\n"), "{text}");
    }

    #[test]
    fn a_credential_that_the_file_cannot_hold_is_refused() {
        assert!(validate_doc(&document(&json!({ "GOVEE_API_KEY": "a'b" }))).is_err());
        assert!(validate_doc(&document(&json!({ "GOVEE_API_KEY": "a\nb" }))).is_err());
        assert!(validate_doc(&document(&json!({ "PATH": "x" }))).is_err());
    }
}
