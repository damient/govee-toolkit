//! `GET /api/devices` reads `config.yaml` and answers at once. `GET /api/scan`
//! answers when the `lan` scan window ends.

use std::collections::BTreeMap;
use std::sync::Arc;

use axum::Json;
use axum::extract::{Path, State};
use axum::response::{IntoResponse, Response};
use govee_toolkit::{Config, DeviceConfig, DeviceId, Govee, Mode, Walk};
use serde_json::{Value, json};
use tokio::sync::Mutex;

use crate::fade::Fades;
use crate::fault::failed;
use crate::shown::Shown;
use crate::storage::Storage;
use crate::{rooms, unanswered};

/// The one mode of the server. `config.yaml` is shared with the CLI, so a light
/// that it does not enable for this mode stays out of `GET /api/devices`.
pub(crate) const MODE: Mode = Mode::Lan;

/// Starts on the first request, so that a UI-only server opens no socket.
#[derive(Debug, Default)]
pub(crate) struct Sdk {
    /// `None` reads the configuration of the system.
    storage: Option<Storage>,
    rooms: Arc<rooms::Store>,
    govee: Mutex<Option<Arc<Govee>>>,
    shown: Shown,
    fades: Fades,
}

impl Sdk {
    pub(crate) fn new(storage: Option<Storage>, rooms: Arc<rooms::Store>) -> Self {
        Self {
            storage,
            rooms,
            govee: Mutex::default(),
            shown: Shown::default(),
            fades: Fades::default(),
        }
    }

    pub(crate) async fn get(&self) -> govee_toolkit::Result<Arc<Govee>> {
        let mut govee = self.govee.lock().await;
        if let Some(govee) = &*govee {
            return Ok(Arc::clone(govee));
        }
        let config = self.read_config().await?;
        let started = Arc::new(Govee::start_or_defaults(config, None).await?);
        *govee = Some(Arc::clone(&started));
        Ok(started)
    }

    /// Runs `ask` on the SDK, and once more on the SDK that replaces it when a
    /// catalog update or a reload closes the first one. `ask` must only read:
    /// it can run twice.
    pub(crate) async fn read<T, F>(&self, ask: impl Fn(Arc<Govee>) -> F) -> govee_toolkit::Result<T>
    where
        F: Future<Output = govee_toolkit::Result<T>>,
    {
        match ask(self.get().await?).await {
            Err(error) if error.code() == "released" => ask(self.get().await?).await,
            answer => answer,
        }
    }

    /// Current, because every write of the server calls [`Sdk::reload`].
    pub(crate) fn config<'a>(&self, govee: &'a Govee) -> Option<&'a Config> {
        self.storage.is_some().then(|| govee.config())
    }

    pub(crate) fn storage(&self) -> Option<&Storage> {
        self.storage.as_ref()
    }

    /// Reads `config.yaml` only while the SDK is not started, or while a start
    /// or a reload holds it.
    pub(crate) fn skus(&self) -> BTreeMap<DeviceId, String> {
        let started = self.govee.try_lock().ok().and_then(|govee| govee.clone());
        match started.as_deref().and_then(|govee| self.config(govee)) {
            Some(config) => crate::facts::config_skus(config),
            None => crate::facts::skus(self.storage()),
        }
    }

    pub(crate) fn shown(&self) -> &Shown {
        &self.shown
    }

    pub(crate) fn fades(&self) -> &Fades {
        &self.fades
    }

    pub(crate) fn rooms(&self) -> Arc<rooms::Store> {
        Arc::clone(&self.rooms)
    }

    async fn read_config(&self) -> govee_toolkit::Result<Option<Config>> {
        let Some(storage) = self.storage.clone() else {
            return Ok(None);
        };
        let path = storage.config.display().to_string();
        let read = tokio::task::spawn_blocking(move || storage.sdk_config()).await;
        read.map_err(|e| govee_toolkit::Error::Config {
            path,
            reason: e.to_string(),
        })?
        .map(Some)
    }

    /// Closes the SDK, so that the next request starts it with the catalog
    /// in use.
    pub(crate) async fn restart(&self) {
        if let Some(current) = self.govee.lock().await.take() {
            // A failed close leaves nothing to undo.
            let _ = current.close().await;
        }
    }

    /// When [`Govee::reconfigure`] fails, the SDK closes and the next request
    /// starts it again.
    pub(crate) async fn reload(&self) {
        let mut govee = self.govee.lock().await;
        let Some(current) = govee.take() else {
            return;
        };
        let next = match self.read_config().await {
            Ok(Some(config)) => current.reconfigure(config).ok(),
            _ => None,
        };
        if next.is_none() {
            // A failed close leaves nothing to undo.
            let _ = current.close().await;
        }
        *govee = next.map(Arc::new);
    }
}

fn kind(govee: &Govee, sku: Option<&str>) -> (Option<String>, Option<String>) {
    let Some(file) = sku.and_then(|sku| govee.catalog().device(sku).ok()) else {
        return (None, None);
    };
    (Some(file.family.clone()), file.category.clone())
}

fn scanned(govee: &Govee, device: &govee_toolkit::Device, config: Option<&Config>) -> Value {
    let mut value = device.to_json(Some(MODE));
    if let Some(fields) = value.as_object_mut() {
        let (family, category) = kind(govee, Some(&device.sku));
        fields.insert("family".to_owned(), json!(family));
        fields.insert("category".to_owned(), json!(category));
        let length = crate::facts::length_m(Some(&device.sku));
        fields.insert("length_m".to_owned(), json!(length));
        let chain = crate::facts::chain(Some(&device.sku));
        fields.insert("units".to_owned(), json!(chain.map(|c| c.0)));
        fields.insert("spacing_m".to_owned(), json!(chain.map(|c| c.1)));
        let name = config.and_then(|config| config.name_for(&device.id));
        let configured = config.is_some_and(|config| config.devices.contains_key(&device.id));
        fields.insert("name".to_owned(), json!(name));
        fields.insert("configured".to_owned(), json!(configured));
    }
    value
}

fn entry(govee: &Govee, id: &DeviceId, entry: &DeviceConfig) -> Value {
    let (family, category) = kind(govee, entry.sku.as_deref());
    let chain = crate::facts::chain(entry.sku.as_deref());
    // Recorded state, no packet: an unknown device waits for a scan.
    let reachable = govee
        .device(id, Some(MODE))
        .ok()
        .and_then(|handle| handle.health(MODE))
        .is_some_and(|health| health.available);
    json!({
        "id": id.to_string(),
        "sku": entry.sku,
        "name": entry.name,
        "family": family,
        "category": category,
        "length_m": crate::facts::length_m(entry.sku.as_deref()),
        "units": chain.map(|c| c.0),
        "spacing_m": chain.map(|c| c.1),
        "reachable": reachable,
    })
}

fn reached(config: &Config) -> impl Iterator<Item = (&DeviceId, &DeviceConfig)> {
    config
        .devices
        .iter()
        .filter(|(id, _)| config.modes_for(id).contains(&MODE))
}

pub(crate) async fn list(State(sdk): State<Arc<Sdk>>) -> Response {
    let found = async {
        let govee = sdk.get().await?;
        govee_toolkit::Result::Ok(
            sdk.config(&govee)
                .into_iter()
                .flat_map(reached)
                .map(|(id, record)| entry(&govee, id, record))
                .collect::<Vec<_>>(),
        )
    }
    .await;
    match found {
        Ok(devices) => Json(json!({ "devices": devices })).into_response(),
        Err(error) => failed(&error),
    }
}

pub(crate) async fn scan(State(sdk): State<Arc<Sdk>>) -> Response {
    let sdk = &sdk;
    let found = sdk
        .read(|govee| async move {
            let devices = govee.scan(Some(&[MODE])).await?;
            let config = sdk.config(&govee);
            Ok(devices
                .iter()
                .map(|device| scanned(&govee, device, config))
                .collect::<Vec<_>>())
        })
        .await;
    match found {
        Ok(devices) => Json(json!({ "devices": devices })).into_response(),
        Err(error) => failed(&error),
    }
}

/// Answers when the walk of `govee identify` ends, after some seconds.
pub(crate) async fn identify(State(sdk): State<Arc<Sdk>>, Path(id): Path<String>) -> Response {
    let report = async {
        let govee = sdk.get().await?;
        govee.identify(Some(&[id]), &Walk::default(), &()).await
    }
    .await;
    match report {
        Ok(report) => match report.summary("light") {
            None => Json(json!({})).into_response(),
            Some(line) => unanswered(&line),
        },
        Err(error) => failed(&error),
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    const CONFIG: &str = "
defaults:
  modes: [lan]
devices:
  AA:BB:CC:DD:EE:01: {sku: H6008}
  AA:BB:CC:DD:EE:02: {sku: H6008, modes: [lan, cloud]}
  5B05DEE1-F68B-26C3-785D-04752C1A0333: {sku: H6008, modes: [ble]}
";

    #[test]
    fn an_entry_that_the_mode_does_not_reach_stays_out_of_the_list() {
        let config: Config = serde_norway::from_str(CONFIG).unwrap();
        let mut ids: Vec<String> = reached(&config).map(|(id, _)| id.to_string()).collect();
        ids.sort();
        assert_eq!(ids, ["AA:BB:CC:DD:EE:01", "AA:BB:CC:DD:EE:02"]);
    }

    #[tokio::test]
    async fn a_read_runs_again_only_when_the_sdk_closed_during_it() {
        use govee_toolkit::transport::Error;

        let catalog = govee_toolkit::Catalog::embedded().unwrap();
        let sdk = Sdk::default();
        *sdk.govee.lock().await = Some(Arc::new(
            Govee::attach(Config::default(), catalog, []).unwrap(),
        ));

        let calls = std::cell::Cell::new(0);
        let count = &calls;
        let answer = sdk
            .read(|_| async move {
                count.set(count.get() + 1);
                match count.get() {
                    1 => Err(Error::Released { mode: MODE }.into()),
                    call => Ok(call),
                }
            })
            .await;
        assert_eq!(answer.unwrap(), 2);

        calls.set(0);
        let answer: govee_toolkit::Result<()> = sdk
            .read(|_| async move {
                count.set(count.get() + 1);
                Err(Error::ShutDown.into())
            })
            .await;
        assert_eq!(answer.unwrap_err().code(), "shut_down");
        assert_eq!(calls.get(), 1);
    }
}
