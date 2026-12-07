//! `GET /api/scan/ble/added` and `GET /api/scan/lan/{id}`: the lights of
//! `config.yaml` that `ble` hears, and the search for a light on `lan`.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use axum::Json;
use axum::extract::{Path, State};
use axum::response::{IntoResponse, Response};
use govee_toolkit::{Device, DeviceId, Govee, Mode};
use serde_json::{Value, json};

use crate::arp;
use crate::fault::failed;
use crate::same::{configured, ends_with, known, provisioned, wifi_mac};
use crate::setup::{Setup, Wanted, identifies};

/// How long the server looks for a light on `lan` after a setup.
const LAN_SEARCH: Duration = Duration::from_secs(60);

const LAN_RETRY: Duration = Duration::from_secs(2);

pub(crate) async fn added(State(setup): State<Arc<Setup>>) -> Response {
    match heard(&setup).await {
        Ok(devices) => Json(json!({ "devices": devices })).into_response(),
        Err(error) => failed(&error),
    }
}

/// In the order of the `ble` scan.
async fn heard(setup: &Setup) -> govee_toolkit::Result<Vec<Value>> {
    let main = setup.sdk.get().await?;
    let configured = configured(&setup.sdk, &main);
    if configured.is_empty() {
        return Ok(Vec::new());
    }
    let (ble, govee) = setup.get().await?;
    let heard = ble.scan(ble.scan_window()).await?;
    let macs = arp::macs(main.endpoints(Mode::Lan)).await;
    let mut devices: Vec<Value> = Vec::new();
    for (discovered, file) in provisioned(govee.catalog(), heard) {
        let advertised = ble.advertised(&discovered.id);
        let by_name = configured.iter().find(|entry| {
            entry.0.as_str() == discovered.endpoint
                || known(entry, &file.sku, advertised.as_deref())
        });
        let id = match by_name {
            Some((id, _)) => Some(id),
            None => wifi_mac(&govee, &discovered.id)
                .await
                .ok()
                .flatten()
                .and_then(|mac| {
                    configured
                        .iter()
                        .find(|(id, _)| macs.get(id) == Some(&mac) || ends_with(id.as_str(), mac))
                        .map(|(id, _)| id)
                }),
        };
        let Some(id) = id else { continue };
        if devices.iter().any(|device| device["id"] == id.as_str()) {
            continue;
        }
        devices.push(json!({
            "id": id.as_str(),
            "endpoint": discovered.endpoint,
            "identify": identifies(file),
        }));
    }
    Ok(devices)
}

pub(crate) async fn wait(State(setup): State<Arc<Setup>>, Path(id): Path<String>) -> Response {
    let govee = match setup.sdk.get().await {
        Ok(govee) => govee,
        Err(error) => return failed(&error),
    };
    let reachable = search_lan(&govee, false, |devices, _| {
        devices
            .iter()
            .any(|device| device.id.as_str().eq_ignore_ascii_case(&id))
            .then_some(())
    })
    .await
    .is_some();
    Json(json!({ "reachable": reachable })).into_response()
}

pub(crate) async fn lan_ids(setup: &Setup) -> Vec<DeviceId> {
    let Ok(govee) = setup.sdk.get().await else {
        return Vec::new();
    };
    let devices = govee.scan(Some(&[Mode::Lan])).await.unwrap_or_default();
    devices.into_iter().map(|device| device.id).collect()
}

pub(crate) async fn on_lan(setup: &Setup, wanted: &Wanted) -> Option<DeviceId> {
    let govee = setup.sdk.get().await.ok()?;
    search_lan(&govee, wanted.mac.is_some(), |devices, macs| {
        wanted.find(devices, macs).cloned()
    })
    .await
}

async fn search_lan<T>(
    govee: &Govee,
    macs: bool,
    mut found: impl FnMut(&[Device], &HashMap<DeviceId, [u8; 6]>) -> Option<T>,
) -> Option<T> {
    let deadline = tokio::time::Instant::now() + LAN_SEARCH;
    loop {
        if let Ok(devices) = govee.scan(Some(&[Mode::Lan])).await {
            let table = if macs {
                arp::macs(govee.endpoints(Mode::Lan)).await
            } else {
                HashMap::new()
            };
            if let Some(answer) = found(&devices, &table) {
                return Some(answer);
            }
        }
        if tokio::time::Instant::now() + LAN_RETRY >= deadline {
            return None;
        }
        tokio::time::sleep(LAN_RETRY).await;
    }
}
