//! What the device files give Stage: the facts that shape the pixels of a
//! light, and its length. Read from the embedded catalog and the SKUs of
//! `config.yaml`, so that no socket opens.

use std::collections::BTreeMap;
use std::sync::OnceLock;

use govee_toolkit::codec::Geometry;
use govee_toolkit::{Catalog, Config, DeviceId};
use serde_json::Value;

use crate::stage::{DeviceFacts, RoomLight};
use crate::storage::Storage;

fn catalog() -> Option<&'static Catalog> {
    static CATALOG: OnceLock<Option<Catalog>> = OnceLock::new();
    CATALOG.get_or_init(|| Catalog::embedded().ok()).as_ref()
}

/// The device file of a SKU.
pub(crate) fn device(sku: &str) -> Option<&'static govee_toolkit::codec::Device> {
    catalog()?.device(sku).ok()
}

/// The SKU of each device of `config.yaml`. An unreadable file gives none.
pub(crate) fn skus(storage: Option<&Storage>) -> BTreeMap<DeviceId, String> {
    storage
        .and_then(|storage| storage.sdk_config().ok())
        .map(|config| config_skus(&config))
        .unwrap_or_default()
}

/// The SKU of each device of `config`.
pub(crate) fn config_skus(config: &Config) -> BTreeMap<DeviceId, String> {
    config
        .devices
        .iter()
        .filter_map(|(id, entry)| Some((id.clone(), entry.sku.clone()?)))
        .collect()
}

fn text<'a>(extra: &'a BTreeMap<String, Value>, key: &str) -> Option<&'a str> {
    extra.get(key).and_then(Value::as_str)
}

/// The facts of a SKU. An unknown SKU gives none: the light is one pixel.
pub(crate) fn facts(sku: Option<&str>) -> DeviceFacts {
    let Some(file) = sku.and_then(device) else {
        return DeviceFacts::default();
    };
    let extra = &file.measurements.extra;
    let grid = extra.get("segment_grid").and_then(|grid| {
        let pair: Vec<u32> = serde_json::from_value(grid.clone()).ok()?;
        Some([*pair.first()?, *pair.get(1)?])
    });
    DeviceFacts {
        bulb: file.family.contains("bulb"),
        native_pixels: file.capabilities.native_pixels(),
        segment_grid: grid,
        snake: text(extra, "segment_chain") == Some("snake"),
        zone_0_top: text(extra, "zone_0_end") == Some("top"),
    }
}

/// The length of a strip, in metres, from `geometry.length_m`.
pub(crate) fn length_m(sku: Option<&str>) -> Option<f64> {
    match sku.and_then(device)?.geometry.as_ref()? {
        Geometry::Line { length_m } => Some(*length_m),
        _ => None,
    }
}

/// The lights of a room, in the order of `rooms.json`, with their facts.
pub(crate) fn room(devices: &[DeviceId], skus: &BTreeMap<DeviceId, String>) -> Vec<RoomLight> {
    devices
        .iter()
        .map(|id| RoomLight {
            device: id.to_string(),
            facts: facts(skus.get(id).map(String::as_str)),
        })
        .collect()
}
