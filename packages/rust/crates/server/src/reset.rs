//! `POST /api/reset`. The API key, the sharing switch and the other keys of
//! `config.yaml` stay.

use std::sync::Arc;

use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::{Extension, Json};
use govee_toolkit::config::DeviceEdit;
use serde::Deserialize;
use serde_json::json;

use crate::backup::Backup;
use crate::share::Local;
use crate::studio::StudioSettings;
use crate::{events, refuse, refuse_io, storage};

#[allow(clippy::struct_excessive_bools)]
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Reset {
    #[serde(default)]
    prefs: bool,
    #[serde(default)]
    devices: bool,
    #[serde(default)]
    presets: bool,
    #[serde(default)]
    wifi: bool,
    /// The studio ID, the key and the actions of remote access.
    #[serde(default)]
    remote: bool,
    /// The programs of Autopilot. A program that runs stops.
    #[serde(default)]
    autopilot: bool,
}

/// Only a client on this machine can reset.
pub(crate) async fn reset(
    State(backup): State<Arc<Backup>>,
    Extension(local): Extension<Local>,
    Json(body): Json<Reset>,
) -> Response {
    let storage = match backup.admit(local) {
        Ok(storage) => storage,
        Err((status, error)) => return refuse(status, error),
    };
    let any = [
        body.prefs,
        body.devices,
        body.presets,
        body.wifi,
        body.remote,
        body.autopilot,
    ];
    if !any.contains(&true) {
        return refuse(StatusCode::BAD_REQUEST, "choose what to reset");
    }
    let path = storage.config.clone();
    let rooms = Arc::clone(&backup.rooms);
    let layouts = Arc::clone(&backup.stages);
    let dreamview = Arc::clone(&backup.dreamview);
    let store = Arc::clone(&backup.store);
    let server = Arc::clone(&backup.server);
    let saved = Arc::clone(&backup.presets);
    let programs = Arc::clone(&backup.autopilot);
    let Reset {
        prefs,
        devices,
        presets,
        wifi,
        remote,
        autopilot,
    } = body;
    let written = storage::blocking(move || {
        if devices {
            storage::edit_config(&path, &[DeviceEdit::RemoveAll])?;
            rooms.set(None, false)?;
            layouts.set(None, false)?;
            dreamview.set(None, false)?;
        }
        if prefs {
            store.update(|studio| studio.studio.settings = StudioSettings::default())?;
        }
        if presets {
            saved.set(None, false)?;
        }
        if wifi {
            server.update(|server| server.settings.wifi = None)?;
        }
        if remote {
            server.update(|server| server.settings.remote = crate::remote::Settings::default())?;
        }
        if autopilot {
            programs.set(None, false)?;
        }
        Ok(())
    })
    .await;
    if let Err(error) = written {
        return refuse_io(&error);
    }
    if devices {
        backup.sdk.reload().await;
    }
    if remote {
        backup.remote.restart();
    }
    let answer = Json(json!({
        "prefs": prefs,
        "devices": devices,
        "presets": presets,
        "wifi": wifi,
        "remote": remote,
        "autopilot": autopilot,
    }));
    let changed = [
        (devices, "devices"),
        (devices, "rooms"),
        (devices, "stages"),
        (devices, "dreamview"),
        (presets, "presets"),
        (wifi, "wifi"),
        (remote, "remote"),
        (autopilot, "autopilot"),
    ];
    let changed = changed
        .into_iter()
        .filter(|(on, _)| *on)
        .map(|(_, what)| what);
    events::changed(answer.into_response(), changed.collect())
}
