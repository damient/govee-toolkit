//! [`wire`](super::wire) over the platform's Bluetooth stack.
//!
//! The only module that names `btleplug`. It reports what the platform said:
//! no frame is read here, and no advertisement is parsed here.

use std::sync::{Arc, OnceLock};

use async_trait::async_trait;
use btleplug::api::{
    Central as _, CentralState, Characteristic, Manager as _, Peripheral as _, ScanFilter,
    WriteType,
};
use btleplug::platform::{Adapter as Central, Manager, Peripheral as Peer};
use futures_util::StreamExt as _;
use tokio::sync::OnceCell;
use uuid::Uuid;

use crate::ble::wire::{Heard, NoRadio, Notifications};

/// The machine's first Bluetooth adapter.
///
/// The adapter is claimed on first use, so a transport starts on a machine
/// whose radio is off and the first command is what reports it.
#[derive(Debug, Default)]
pub struct Radio {
    central: OnceCell<Central>,
}

impl Radio {
    /// A radio that has claimed nothing yet.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The adapter, claimed if it has not been already.
    async fn central(&self) -> std::io::Result<&Central> {
        self.central
            .get_or_try_init(|| async {
                // A stopped `bluetoothd` on Linux fails here.
                let manager = Manager::new().await.map_err(|e| no_radio(&e))?;
                manager
                    .adapters()
                    .await
                    .map_err(|e| no_radio(&e))?
                    .into_iter()
                    .next()
                    .ok_or_else(|| {
                        std::io::Error::new(
                            std::io::ErrorKind::NotFound,
                            NoRadio("this machine reports no Bluetooth adapter".to_owned()),
                        )
                    })
            })
            .await
    }
}

#[async_trait]
impl crate::ble::wire::Adapter for Radio {
    async fn start_scan(&self) -> std::io::Result<()> {
        let central = self.central().await?;
        // `Unknown` includes a refused permission: the scan reports it.
        if central.adapter_state().await.map_err(|e| io(&e))? == CentralState::PoweredOff {
            return Err(std::io::Error::other(NoRadio(
                "the Bluetooth radio is off".to_owned(),
            )));
        }
        central
            .start_scan(ScanFilter::default())
            .await
            .map_err(|e| scan_refused(&e))
    }

    async fn stop_scan(&self) -> std::io::Result<()> {
        self.central().await?.stop_scan().await.map_err(|e| io(&e))
    }

    async fn heard(&self) -> std::io::Result<Vec<Heard>> {
        let peripherals = self
            .central()
            .await?
            .peripherals()
            .await
            .map_err(|e| io(&e))?;
        let mut heard = Vec::with_capacity(peripherals.len());
        for peripheral in peripherals {
            // A peripheral the platform has forgotten, or one that advertises
            // no name, is not an error. It is one fewer device on the air.
            let Ok(Some(properties)) = peripheral.properties().await else {
                continue;
            };
            let Some(name) = properties
                .local_name
                .or(properties.advertisement_name)
                .filter(|name| !name.is_empty())
            else {
                continue;
            };
            heard.push(Heard {
                endpoint: peripheral.id().to_string(),
                name,
                adverts: properties.manufacturer_data.into_iter().collect(),
            });
        }
        Ok(heard)
    }

    async fn peripheral(
        &self,
        endpoint: &str,
    ) -> std::io::Result<Option<Arc<dyn crate::ble::wire::Peripheral>>> {
        let peripherals = self
            .central()
            .await?
            .peripherals()
            .await
            .map_err(|e| io(&e))?;
        let mut matching = peripherals
            .into_iter()
            .filter(|p| p.id().to_string().eq_ignore_ascii_case(endpoint));
        let Some(found) = matching.next() else {
            return Ok(None);
        };
        let others = matching.count();
        if others > 0 {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                format!(
                    "{} peripherals carry this handle, so it names none of them",
                    others + 1
                ),
            ));
        }
        Ok(Some(Arc::new(Device::new(found))))
    }
}

/// One peripheral the platform holds.
#[derive(Debug)]
struct Device {
    peer: Peer,
    /// What discovery found. `Peer::characteristics` clones the whole table on
    /// every call, and a write runs at the device's budgeted rate, so the
    /// table is read once and kept.
    known: OnceLock<Vec<Characteristic>>,
}

impl Device {
    fn new(peer: Peer) -> Self {
        Self {
            peer,
            known: OnceLock::new(),
        }
    }

    /// The characteristic under a UUID, among those discovery found.
    fn characteristic(&self, uuid: Uuid) -> std::io::Result<Characteristic> {
        let found = match self.known.get() {
            Some(known) => known.iter().find(|c| c.uuid == uuid).cloned(),
            None => self
                .peer
                .characteristics()
                .into_iter()
                .find(|c| c.uuid == uuid),
        };
        found.ok_or_else(|| {
            std::io::Error::new(
                std::io::ErrorKind::Unsupported,
                format!("the device carries no characteristic {uuid}"),
            )
        })
    }
}

#[async_trait]
impl crate::ble::wire::Peripheral for Device {
    async fn is_connected(&self) -> std::io::Result<bool> {
        self.peer.is_connected().await.map_err(|e| io(&e))
    }

    async fn connect(&self) -> std::io::Result<()> {
        self.peer.connect().await.map_err(|e| unreachable(&e))
    }

    async fn disconnect(&self) -> std::io::Result<()> {
        self.peer.disconnect().await.map_err(|e| io(&e))
    }

    async fn discover(&self) -> std::io::Result<Vec<Uuid>> {
        self.peer.discover_services().await.map_err(|e| io(&e))?;
        let known: Vec<Characteristic> = self.peer.characteristics().into_iter().collect();
        let uuids = known.iter().map(|c| c.uuid).collect();
        let _ = self.known.set(known);
        Ok(uuids)
    }

    async fn subscribe(&self, characteristic: Uuid) -> std::io::Result<Notifications> {
        let subject = self.characteristic(characteristic)?;
        self.peer.subscribe(&subject).await.map_err(|e| io(&e))?;
        let stream = self.peer.notifications().await.map_err(|e| io(&e))?;
        Ok(Box::pin(stream.filter_map(
            move |notification| async move {
                (notification.uuid == characteristic).then_some(notification.value)
            },
        )))
    }

    async fn write(&self, characteristic: Uuid, frame: &[u8]) -> std::io::Result<()> {
        let subject = self.characteristic(characteristic)?;
        self.peer
            .write(&subject, frame, WriteType::WithoutResponse)
            .await
            .map_err(|e| io(&e))
    }
}

/// Windows answers `ERROR_DEVICE_NOT_AVAILABLE` to a scan when the radio goes
/// off after the state check. `btleplug` carries the HRESULT in the text alone.
const RADIO_OFF: &str = "0x800710DF";

fn scan_refused(source: &btleplug::Error) -> std::io::Error {
    if source.to_string().contains(RADIO_OFF) {
        no_radio(source)
    } else {
        io(source)
    }
}

fn no_radio(source: &btleplug::Error) -> std::io::Error {
    std::io::Error::other(NoRadio(source.to_string()))
}

/// The device is off, out of range or held by another controller.
fn unreachable(source: &btleplug::Error) -> std::io::Error {
    std::io::Error::new(std::io::ErrorKind::HostUnreachable, source.to_string())
}

/// Windows answers `NotConnected` when the device stops answering on an open
/// link, service discovery included.
fn io(source: &btleplug::Error) -> std::io::Error {
    if matches!(source, btleplug::Error::NotConnected) {
        unreachable(source)
    } else {
        std::io::Error::other(source.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ble::link::adapter;

    #[test]
    fn a_bluetooth_stack_that_does_not_answer_is_no_radio() {
        let stopped = btleplug::Error::Other("Could not activate remote peer 'org.bluez'".into());
        assert_eq!(
            adapter("ble", "starting a scan", no_radio(&stopped)).code(),
            "no_radio"
        );
    }

    #[test]
    fn a_connection_that_fails_is_no_host() {
        let gone = btleplug::Error::Other("Not connected".into());
        assert!(adapter("AA:BB", "connecting", unreachable(&gone)).no_host());
    }

    #[test]
    fn a_link_that_drops_during_discovery_is_no_host() {
        let dropped = io(&btleplug::Error::NotConnected);
        assert!(adapter("AA:BB", "discovering services", dropped).no_host());
        let other = io(&btleplug::Error::PermissionDenied);
        assert!(!adapter("AA:BB", "discovering services", other).no_host());
    }
}
