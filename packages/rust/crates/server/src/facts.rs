//! The facts that shape the pixels of a light, from the catalog in use and the
//! SKUs of `config.yaml`. No socket opens.

use std::collections::BTreeMap;
use std::sync::{PoisonError, RwLock};

use govee_toolkit::codec::Geometry;
use govee_toolkit::{Catalog, Config, DeviceId, installed};
use serde_json::Value;

use crate::stage::{DeviceFacts, RoomLight};
use crate::storage::Storage;

/// A catalog update leaks the catalog it replaces: one update a day at most.
static CATALOG: RwLock<Option<&'static Catalog>> = RwLock::new(None);

fn catalog() -> Option<&'static Catalog> {
    if let Some(catalog) = *CATALOG.read().unwrap_or_else(PoisonError::into_inner) {
        return Some(catalog);
    }
    let loaded = installed::load().ok()?.catalog;
    let mut slot = CATALOG.write().unwrap_or_else(PoisonError::into_inner);
    Some(*slot.get_or_insert_with(|| Box::leak(Box::new(loaded))))
}

pub(crate) fn reload(catalog: Catalog) {
    *CATALOG.write().unwrap_or_else(PoisonError::into_inner) = Some(Box::leak(Box::new(catalog)));
}

pub(crate) fn device(sku: &str) -> Option<&'static govee_toolkit::codec::Device> {
    catalog()?.device(sku).ok()
}

/// An unreadable `config.yaml` gives none.
pub(crate) fn skus(storage: Option<&Storage>) -> BTreeMap<DeviceId, String> {
    storage
        .and_then(|storage| storage.sdk_config().ok())
        .map(|config| config_skus(&config))
        .unwrap_or_default()
}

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

/// An unknown SKU gives the defaults: the light is one pixel.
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

pub(crate) fn length_m(sku: Option<&str>) -> Option<f64> {
    match sku.and_then(device)?.geometry.as_ref()? {
        Geometry::Line { length_m } => Some(*length_m),
        _ => None,
    }
}

pub(crate) fn room(devices: &[DeviceId], skus: &BTreeMap<DeviceId, String>) -> Vec<RoomLight> {
    devices
        .iter()
        .map(|id| RoomLight {
            device: id.to_string(),
            facts: facts(skus.get(id).map(String::as_str)),
        })
        .collect()
}
