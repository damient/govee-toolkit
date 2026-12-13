//! `/api/backup`: a zip of `backup.json` and of the work folder. The document
//! can carry the API key.

mod archive;
pub(crate) mod folder;
mod import;
mod parts;

use std::collections::BTreeMap;
use std::io;
use std::path::Path;
use std::sync::Arc;

use axum::extract::State;
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use govee_toolkit::config::{CloudConfig, KEY_ENV};
use govee_toolkit::{Config, Env};
pub(crate) use import::import;
pub(crate) use parts::PARTS;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::devices::Sdk;
use crate::server::{self, Server};
use crate::share::Share;
use crate::storage::{self, Storage};
use crate::studio::{Store, Studio};
use crate::{basic_scenes, compat, dreamview, pads, presets, refuse, rooms, stages};

const FORMAT: &str = "govee-toolkit-backup";
/// The parse error names fields that a user does not know.
pub(crate) const NOT_A_BACKUP: &str = "this file is not a backup of govee-toolkit";
#[derive(Debug, Serialize, Deserialize)]
struct Document<Server = Value, Part = Value> {
    format: String,
    #[serde(default)]
    server: Server,
    #[serde(default)]
    studio: Part,
    /// The text of the configuration file, comments included.
    config: Option<String>,
    credentials: Option<BTreeMap<String, String>>,
    /// The stores of [`PARTS`] by key. A store with no key, or `null`, gets
    /// its default. `validate` refuses any other key.
    #[serde(flatten)]
    parts: serde_json::Map<String, Value>,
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
    pub(crate) basic: Arc<basic_scenes::Store>,
    pub(crate) pads: Arc<pads::Store>,
    pub(crate) folder: Arc<crate::work::Folder>,
}

impl Backup {
    pub(crate) fn admit(&self) -> Result<&Storage, Response> {
        self.storage
            .as_ref()
            .ok_or_else(|| refuse(StatusCode::NOT_FOUND, "this server keeps no files"))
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

/// The zip streams: the audio of the work folder does not stay in memory.
pub(crate) async fn export(State(backup): State<Arc<Backup>>) -> Response {
    let storage = match backup.admit() {
        Ok(storage) => storage,
        Err(answer) => return answer,
    };
    let storage = storage.clone();
    let shared = Arc::clone(&backup);
    let parts = storage::blocking(move || {
        let config = storage::read(&storage.config)?;
        let key = key(&storage, config.as_deref()).map_err(storage::invalid)?;
        let backup = shared;
        let settings = backup.store.get();
        let parts = PARTS
            .iter()
            .map(|part| Ok((part.key().to_owned(), part.export(&backup)?)))
            .collect::<io::Result<_>>()?;
        let document = Document {
            format: FORMAT.to_owned(),
            server: Server::clone(&backup.server.get()),
            studio: settings.studio.clone(),
            config,
            credentials: key.map(|key| BTreeMap::from([(KEY_ENV.to_owned(), key)])),
            parts,
        };
        let text = serde_json::to_string_pretty(&document).map_err(storage::invalid)?;
        let work = backup.folder.path().unwrap_or_else(|| storage.work.clone());
        Ok::<_, io::Error>((text, archive::files(&work)?))
    })
    .await;
    match parts {
        Ok((text, files)) => (
            [
                (header::CONTENT_TYPE, "application/zip"),
                // A name here wins over the local date that Studio gives.
                (header::CONTENT_DISPOSITION, "attachment"),
                (header::CACHE_CONTROL, "no-store"),
            ],
            archive::stream(text, files),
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
    /// One per item of [`PARTS`], in its order.
    pub(crate) parts: Vec<Option<Value>>,
}

pub(crate) fn validate(body: &[u8], credentials: &Path) -> Result<Plan, String> {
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
        .and_then(Value::as_str)
        .filter(|server| compat::newer_server(server))
        .map(str::to_owned);
    let refused = || match &newer {
        Some(newer) => compat::refusal(crate::studio::VERSION, Some(newer)),
        None => NOT_A_BACKUP.to_owned(),
    };
    let mut document: Document = serde_json::from_value(value).map_err(|_| refused())?;
    if document
        .parts
        .keys()
        .any(|key| PARTS.iter().all(|part| part.key() != key))
    {
        return Err(refused());
    }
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
    let parts = PARTS
        .iter()
        .map(|part| match document.parts.remove(part.key()) {
            None | Some(Value::Null) => Ok(None),
            Some(value) => part
                .checked(value)
                .map(Some)
                .map_err(|error| error.unwrap_or_else(refused)),
        })
        .collect::<Result<_, _>>()?;
    Ok(Plan {
        config: document.config,
        studio,
        server,
        credentials,
        parts,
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
    for (part, value) in PARTS.iter().zip(plan.parts) {
        part.set(backup, value, keep)?;
    }
    backup.stages.keep_rooms(&backup.rooms.get().ids())?;
    backup.server.set(Some(plan.server), keep)?;
    backup.store.set(Some(plan.studio), keep)
}

pub(crate) fn routes(backup: Arc<Backup>) -> axum::Router {
    use axum::extract::DefaultBodyLimit;
    use axum::routing::{get, post};
    axum::Router::new()
        .route(
            "/backup",
            get(export).post(import).layer(DefaultBodyLimit::disable()),
        )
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

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use serde_json::json;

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
    fn a_part_can_be_null_and_an_unknown_key_is_refused() {
        let mut body = json!({
            "format": FORMAT,
            "server": { "version": "0.1.0" },
            "studio": { "version": "0.1.0" },
            "config": null,
            "credentials": null,
            "rooms": null,
        });
        let plan = validate_doc(body.to_string().as_bytes()).unwrap();
        assert!(plan.parts.iter().all(Option::is_none));
        body.as_object_mut()
            .unwrap()
            .insert("lamps".to_owned(), json!([]));
        assert_eq!(
            validate_doc(body.to_string().as_bytes()).unwrap_err(),
            NOT_A_BACKUP
        );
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
