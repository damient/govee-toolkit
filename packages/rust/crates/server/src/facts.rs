//! What the device files give Stage: the facts that shape the pixels of a
//! light, and its length. Read from the embedded catalog and the SKUs of
//! `config.yaml`, so that no socket opens.

use std::collections::BTreeMap;
use std::sync::OnceLock;

use govee_toolkit::codec::Geometry;
use govee_toolkit::{Catalog, DeviceId};
use govee_toolkit_stage::{DeviceFacts, RoomLight};
use serde_json::Value;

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
    let Some(config) = storage.and_then(|storage| storage.sdk_config().ok()) else {
        return BTreeMap::new();
    };
    config
        .devices
        .into_iter()
        .filter_map(|(id, entry)| Some((id, entry.sku?)))
        .collect()
}

fn text(extra: &BTreeMap<String, Value>, key: &str) -> Option<String> {
    extra.get(key).and_then(Value::as_str).map(str::to_owned)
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
        family: Some(file.family.clone()),
        native_pixels: file.capabilities.native_pixels(),
        segment_grid: grid,
        segment_chain: text(extra, "segment_chain"),
        zone_0_end: text(extra, "zone_0_end"),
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
