//! `GET /api/scan/ble` and `POST /api/provision/{endpoint}`: put a light that
//! only `ble` reaches on the Wi-Fi network, then find it on `lan`.
//!
//! The setup holds an SDK of its own that enables `ble` alone. The SDK of
//! [`crate::devices`] serves `lan`, and its configuration enables no `ble`.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use govee_toolkit::ble::Transport as Ble;
use govee_toolkit::codec::{Device, Role, Support};
use govee_toolkit::{Config, DeviceId, Govee, LanControl, Mode, WifiCredentials};
use serde::Deserialize;
use serde_json::{Value, json};
use tokio::sync::Mutex;

use crate::devices::Sdk;
use crate::fault::failed;
use crate::studio::{Store, Wifi};
use crate::{arp, refuse, wifi};

/// How long the server looks for a light on `lan` after the setup.
pub(crate) const LAN_SEARCH: Duration = Duration::from_secs(60);

/// The pause between two `lan` scans of that search.
const LAN_RETRY: Duration = Duration::from_secs(2);

const ENABLES_BLE: &str = "defaults:\n  modes: [ble]\n";

#[derive(Debug)]
pub(crate) struct Setup {
    sdk: Arc<Sdk>,
    store: Arc<Store>,
    /// `None` starts a transport on the adapter of the system.
    given: Option<Ble>,
    started: Mutex<Option<(Ble, Arc<Govee>)>>,
    /// Held for the whole of one provisioning.
    pub(crate) busy: Mutex<()>,
}

impl Setup {
    pub(crate) fn new(sdk: Arc<Sdk>, store: Arc<Store>, given: Option<Ble>) -> Self {
        Self {
            sdk,
            store,
            given,
            started: Mutex::default(),
            busy: Mutex::default(),
        }
    }

    pub(crate) async fn get(&self) -> govee_toolkit::Result<(Ble, Arc<Govee>)> {
        let mut started = self.started.lock().await;
        if let Some((ble, govee)) = &*started {
            return Ok((ble.clone(), Arc::clone(govee)));
        }
        let catalog = self.sdk.get().await?.catalog().clone();
        let ble = match &self.given {
            Some(ble) => ble.clone(),
            None => Ble::start(govee_toolkit::ble::Options::default(), &catalog)?,
        };
        let config: Config =
            serde_norway::from_str(ENABLES_BLE).map_err(|e| govee_toolkit::Error::Config {
                path: String::new(),
                reason: e.to_string(),
            })?;
        let govee = Arc::new(Govee::attach(
            config,
            catalog,
            [Arc::new(ble.clone()) as Arc<dyn govee_toolkit::Transport>],
        )?);
        *started = Some((ble.clone(), Arc::clone(&govee)));
        Ok((ble, govee))
    }
}

/// Whether `POST /api/ble/{endpoint}/identify` can light the light: the walk
/// sends `power` and `color`.
fn identifies(device: &Device) -> bool {
    [Role::Power, Role::Color]
        .into_iter()
        .all(|role| device.command_for(Mode::Ble, role).is_some())
}

/// A light that the setup can put on the network, and that `lan` then
/// reaches.
fn provisions(device: &Device) -> bool {
    let transfer = [Role::WifiProvision, Role::WifiProvisionWithApi]
        .into_iter()
        .any(|role| device.command_for(Mode::Ble, role).is_some());
    transfer && device.modes.get(Mode::Lan).support != Support::None
}

pub(crate) async fn scan(State(setup): State<Arc<Setup>>) -> Response {
    match found(&setup).await {
        Ok(devices) => Json(json!({ "devices": devices })).into_response(),
        Err(error) => failed(&error),
    }
}

async fn found(setup: &Setup) -> govee_toolkit::Result<Vec<Value>> {
    let main = setup.sdk.get().await?;
    let (ble, govee) = setup.get().await?;
    let lan_scan = main.scan(Some(&[Mode::Lan]));
    let (heard, on_lan) = tokio::join!(ble.scan(ble.scan_window()), lan_scan);
    let heard = heard?;
    // A `lan` scan that fails leaves the configuration to compare with.
    let mut known: Vec<(String, Option<String>)> = on_lan
        .unwrap_or_default()
        .into_iter()
        .map(|device| (device.id.to_string(), Some(device.sku)))
        .collect();
    if let Some(config) = setup.sdk.config(&main) {
        known.extend(
            config
                .devices
                .iter()
                .map(|(id, entry)| (id.to_string(), entry.sku.clone())),
        );
    }
    let on_lan: Vec<[u8; 6]> = arp::macs(main.endpoints(Mode::Lan))
        .await
        .into_values()
        .collect();

    let catalog = govee.catalog();
    let mut devices = Vec::new();
    for discovered in heard {
        let Ok(file) = catalog.device(&discovered.sku) else {
            continue;
        };
        if !provisions(file) || known.iter().any(|(id, _)| *id == discovered.endpoint) {
            continue;
        }
        let advertised = ble.advertised(&discovered.id);
        let named = known.iter().any(|(id, sku)| {
            sku.as_deref()
                .is_some_and(|sku| sku.eq_ignore_ascii_case(&file.sku))
                && advertised
                    .as_deref()
                    .is_some_and(|name| crate::same::name_matches(name, id))
        });
        if named {
            continue;
        }
        let handle = govee.device(discovered.id.as_str(), Some(Mode::Ble))?;
        if let Ok(mac) = handle.wifi_mac().await
            && (on_lan.contains(&mac)
                || known.iter().any(|(id, _)| crate::same::ends_with(id, mac)))
        {
            continue;
        }
        devices.push(json!({
            "endpoint": discovered.endpoint,
            "sku": file.sku,
            "name": file.name,
            "family": file.family,
            "category": catalog.category(&file.sku),
            "advertised": advertised,
            "identify": identifies(file),
        }));
    }
    Ok(devices)
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Body {
    network: Option<String>,
    password: Option<String>,
    #[serde(default)]
    save: bool,
}

pub(crate) async fn provision(
    State(setup): State<Arc<Setup>>,
    Path(endpoint): Path<String>,
    body: Option<Json<Body>>,
) -> Response {
    let Json(body) = body.unwrap_or_default();
    let Ok(_busy) = setup.busy.try_lock() else {
        return refuse_code(StatusCode::CONFLICT, "busy", "another light is in setup");
    };
    let wifi = match body.network {
        Some(network) => Wifi {
            network,
            password: body.password.unwrap_or_default(),
        },
        None => match setup.store.get().server.settings.wifi.clone() {
            Some(wifi) => wifi,
            None => {
                return refuse_code(
                    StatusCode::CONFLICT,
                    "wifi_missing",
                    "no Wi-Fi network is saved",
                );
            }
        },
    };
    if let Some(error) = wifi::invalid(&wifi.network, &wifi.password) {
        return refuse(StatusCode::BAD_REQUEST, &error);
    }
    if body.save
        && let Err(error) = wifi::save(Arc::clone(&setup.store), Some(wifi.clone())).await
    {
        return refuse(StatusCode::INTERNAL_SERVER_ERROR, &error.to_string());
    }
    match run(&setup, &endpoint, &wifi).await {
        Ok(answer) => Json(answer).into_response(),
        Err(error) => failed(&error),
    }
}

async fn run(setup: &Setup, endpoint: &str, wifi: &Wifi) -> govee_toolkit::Result<Value> {
    let (ble, govee) = setup.get().await?;
    let handle = govee.device(endpoint, Some(Mode::Ble))?;
    handle.ensure_known().await?;
    let wanted = Wanted {
        // Read before the transfer: the light can drop the link once it joins.
        mac: handle.wifi_mac().await.ok(),
        sku: ble.sku(handle.id()).unwrap_or_default(),
        before: lan_ids(setup).await,
    };
    let credentials = WifiCredentials {
        network: wifi.network.clone(),
        password: wifi.password.clone(),
        utc_offset_hours: 0,
        utc_offset_minutes: 0,
    };
    let done = handle.join_wifi(&credentials).await?;
    let id = on_lan(setup, &wanted).await;
    Ok(json!({
        "id": id.as_ref().map(ToString::to_string),
        "joined": done.joined.as_str(),
        "lan_control": match done.lan_control {
            LanControl::On => "on",
            LanControl::NotDeclared => "manual",
        },
        "reachable": id.is_some(),
    }))
}

/// What tells the provisioned light apart on `lan`.
struct Wanted {
    /// The Wi-Fi MAC, read over `ble`.
    mac: Option<[u8; 6]>,
    sku: String,
    /// The identities that answered `lan` before the transfer.
    before: Vec<DeviceId>,
}

impl Wanted {
    /// In order: the device whose IP has the Wi-Fi MAC in the table of the
    /// host, the device whose identity ends with that MAC, a new identity of
    /// the SKU.
    fn find<'a>(
        &self,
        devices: &'a [govee_toolkit::Device],
        macs: &HashMap<DeviceId, [u8; 6]>,
    ) -> Option<&'a DeviceId> {
        let by_mac = self.mac.and_then(|mac| {
            let by_table = devices
                .iter()
                .find(|device| macs.get(&device.id) == Some(&mac));
            by_table.or_else(|| {
                devices
                    .iter()
                    .find(|device| crate::same::ends_with(device.id.as_str(), mac))
            })
        });
        let new = || {
            devices.iter().find(|device| {
                device.sku.eq_ignore_ascii_case(&self.sku) && !self.before.contains(&device.id)
            })
        };
        by_mac.or_else(new).map(|device| &device.id)
    }
}

async fn lan_ids(setup: &Setup) -> Vec<DeviceId> {
    let Ok(govee) = setup.sdk.get().await else {
        return Vec::new();
    };
    let devices = govee.scan(Some(&[Mode::Lan])).await.unwrap_or_default();
    devices.into_iter().map(|device| device.id).collect()
}

/// The provisioned light on `lan`, from scans that run for [`LAN_SEARCH`] at
/// most.
async fn on_lan(setup: &Setup, wanted: &Wanted) -> Option<DeviceId> {
    let govee = setup.sdk.get().await.ok()?;
    let deadline = tokio::time::Instant::now() + LAN_SEARCH;
    loop {
        if let Ok(devices) = govee.scan(Some(&[Mode::Lan])).await {
            let macs = match wanted.mac {
                Some(_) => arp::macs(govee.endpoints(Mode::Lan)).await,
                None => HashMap::new(),
            };
            if let Some(id) = wanted.find(&devices, &macs) {
                return Some(id.clone());
            }
        }
        if tokio::time::Instant::now() + LAN_RETRY >= deadline {
            return None;
        }
        tokio::time::sleep(LAN_RETRY).await;
    }
}

fn refuse_code(status: StatusCode, code: &str, error: &str) -> Response {
    (status, Json(json!({ "error": error, "code": code }))).into_response()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn device(id: &str, sku: &str) -> govee_toolkit::Device {
        govee_toolkit::Device {
            id: DeviceId::new(id),
            sku: sku.to_owned(),
            name: None,
            groups: Vec::new(),
            modes: vec![Mode::Lan],
            health: std::collections::BTreeMap::new(),
        }
    }

    #[test]
    fn a_new_identity_of_the_sku_is_the_light_where_the_mac_matches_nothing() {
        let wanted = Wanted {
            mac: Some([0xd4, 0x13, 0x68, 0x7d, 0x27, 0x48]),
            sku: "H6022".to_owned(),
            before: vec![DeviceId::new("AA:AA:AA:AA:AA:AA:AA:01")],
        };
        let devices = [
            device("AA:AA:AA:AA:AA:AA:AA:01", "H6022"),
            device("BB:BB:BB:BB:BB:BB:BB:02", "H6008"),
            device("1C:8B:C4:A2:C0:46:64:6E", "H6022"),
        ];
        assert_eq!(
            wanted.find(&devices, &HashMap::new()).map(DeviceId::as_str),
            Some("1C:8B:C4:A2:C0:46:64:6E")
        );
        assert_eq!(wanted.find(&devices[..2], &HashMap::new()), None);
    }

    #[test]
    fn a_matching_mac_wins_over_a_new_identity() {
        let wanted = Wanted {
            mac: Some([0xd4, 0x13, 0x68, 0x66, 0x65, 0x0a]),
            sku: "H6008".to_owned(),
            before: vec![DeviceId::new("E2:70:D4:13:68:66:65:0A")],
        };
        let devices = [
            device("CC:CC:CC:CC:CC:CC:CC:03", "H6008"),
            device("E2:70:D4:13:68:66:65:0A", "H6008"),
        ];
        assert_eq!(
            wanted.find(&devices, &HashMap::new()).map(DeviceId::as_str),
            Some("E2:70:D4:13:68:66:65:0A")
        );
    }

    #[test]
    fn the_table_of_the_host_wins_over_a_new_identity() {
        let mac = [0xd4, 0x13, 0x68, 0x7d, 0x27, 0x48];
        let wanted = Wanted {
            mac: Some(mac),
            sku: "H6022".to_owned(),
            before: Vec::new(),
        };
        let devices = [
            device("AA:AA:AA:AA:AA:AA:AA:01", "H6022"),
            device("1C:8B:C4:A2:C0:46:64:6E", "H6022"),
        ];
        let macs = HashMap::from([(DeviceId::new("1C:8B:C4:A2:C0:46:64:6E"), mac)]);
        assert_eq!(
            wanted.find(&devices, &macs).map(DeviceId::as_str),
            Some("1C:8B:C4:A2:C0:46:64:6E")
        );
    }
}
