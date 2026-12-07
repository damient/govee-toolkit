//! `presets.json` and `/api/presets`. Each route changes one preset in the list
//! that the server holds, so a client with an old list loses no preset.

use axum::Json;
use axum::response::{IntoResponse, Response};
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::store::{Checked, Entry, JsonStore, Listed, read_list, version};
use crate::studio::Hex;

pub(crate) const VERSION: &str = "0.1.0";
const PRESETS: usize = 256;
const SKU_MAX: usize = 32;
/// More than the LED count of a device file.
const CELLS_MAX: usize = 1024;
/// Wider than the white range of a device file.
const KELVIN: std::ops::RangeInclusive<u16> = 1000..=12000;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Presets {
    version: String,
    presets: Vec<Preset>,
}

impl Default for Presets {
    fn default() -> Self {
        Self {
            version: VERSION.to_owned(),
            presets: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Preset {
    #[serde(default)]
    id: String,
    name: String,
    sku: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    color: Option<Hex>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    kelvin: Option<u16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    cells: Option<Vec<Hex>>,
    /// In percent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    brightness: Option<u8>,
}

impl Checked for Presets {
    fn checked(self) -> Result<Self, String> {
        version(&self.version, VERSION, "presets")?;
        Ok(Self {
            presets: read_list(self.presets)?,
            ..Self::default()
        })
    }
}

impl Listed for Presets {
    type Entry = Preset;
    const AREA: &'static str = "presets";

    fn entries(&mut self) -> &mut Vec<Preset> {
        &mut self.presets
    }

    fn answer(&self) -> Response {
        Json(json!({ "presets": self.presets })).into_response()
    }
}

impl Entry for Preset {
    const PREFIX: &'static str = "preset-";
    const MAX: usize = PRESETS;
    const NOUN: &'static str = "preset";
    const ONE: &'static str = "preset";
    const PLURAL: &'static str = "presets";

    fn id(&self) -> &str {
        &self.id
    }

    fn id_mut(&mut self) -> &mut String {
        &mut self.id
    }

    fn name_mut(&mut self) -> &mut String {
        &mut self.name
    }

    fn check(&mut self, name: &str) -> Result<(), String> {
        look(self, name)?;
        let sku = &self.sku;
        let plain = |b: u8| b.is_ascii_alphanumeric() || b == b'-' || b == b'_';
        if !(1..=SKU_MAX).contains(&sku.len()) || !sku.bytes().all(plain) {
            return Err(format!("`{sku}` is not a model"));
        }
        Ok(())
    }
}

fn look(preset: &Preset, name: &str) -> Result<(), String> {
    match (&preset.color, preset.kelvin, &preset.cells) {
        (Some(_), None, None) => {}
        (None, Some(kelvin), None) if KELVIN.contains(&kelvin) => {}
        (None, Some(_), None) => {
            return Err(format!(
                "`{name}` has a white outside {} to {} K",
                KELVIN.start(),
                KELVIN.end()
            ));
        }
        (None, None, Some(cells)) if (1..=CELLS_MAX).contains(&cells.len()) => {}
        (None, None, Some(_)) => {
            return Err(format!("`{name}` has more than {CELLS_MAX} cells or none"));
        }
        _ => {
            return Err(format!(
                "`{name}` must have one of `color`, `kelvin` and `cells`"
            ));
        }
    }
    if preset.brightness.is_some_and(|level| level > 100) {
        return Err(format!("`{name}` has a brightness above 100 %"));
    }
    Ok(())
}

pub(crate) type Store = JsonStore<Presets>;

#[cfg(test)]
mod tests;
