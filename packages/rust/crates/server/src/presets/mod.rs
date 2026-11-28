//! `presets.json` and `/api/presets`. Each route changes one preset in the list
//! that the server holds, so a client with an old list loses no preset.

use std::sync::Arc;

use axum::Json;
use axum::extract::{Path as AxumPath, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::store::{Checked, JsonStore, NAME_MAX, last_id};
use crate::studio::Hex;
use crate::{events, refuse, storage};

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
        if self.version != VERSION {
            return Err(format!(
                "the presets have the version {}, which this server does not read: update govee-server",
                self.version
            ));
        }
        if self.presets.iter().any(|preset| preset.id.is_empty()) {
            return Err("the presets are not valid: a preset has no id".to_owned());
        }
        Ok(Self {
            presets: valid(self.presets)?,
            ..Self::default()
        })
    }
}

fn valid(presets: Vec<Preset>) -> Result<Vec<Preset>, String> {
    if presets.len() > PRESETS {
        return Err(format!("there are more than {PRESETS} presets"));
    }
    let mut next = last_id(presets.iter().map(|preset| preset.id.as_str()), "preset-");
    let mut out: Vec<Preset> = Vec::with_capacity(presets.len());
    for mut preset in presets {
        let name = preset.name.trim().to_owned();
        if name.is_empty() || name.chars().count() > NAME_MAX || name.chars().any(char::is_control)
        {
            return Err(format!("a preset name has 1 to {NAME_MAX} characters"));
        }
        look(&preset, &name)?;
        let sku = &preset.sku;
        let plain = |b: u8| b.is_ascii_alphanumeric() || b == b'-' || b == b'_';
        if !(1..=SKU_MAX).contains(&sku.len()) || !sku.bytes().all(plain) {
            return Err(format!("`{sku}` is not a model"));
        }
        let mut id = preset.id.trim().to_owned();
        if id.is_empty() {
            next += 1;
            id = format!("preset-{next}");
        }
        if out.iter().any(|kept| kept.id == id) {
            return Err(format!("two presets have the id `{id}`"));
        }
        preset.id = id;
        preset.name = name;
        out.push(preset);
    }
    Ok(out)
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

#[derive(Debug)]
struct Refusal(StatusCode, String);

impl From<std::io::Error> for Refusal {
    fn from(error: std::io::Error) -> Self {
        Self(StatusCode::INTERNAL_SERVER_ERROR, error.to_string())
    }
}

fn missing(id: &str) -> Refusal {
    Refusal(StatusCode::NOT_FOUND, format!("there is no preset `{id}`"))
}

fn place(list: &[Preset], id: &str) -> Result<usize, Refusal> {
    list.iter()
        .position(|preset| preset.id == id)
        .ok_or_else(|| missing(id))
}

impl Store {
    /// A failed check or write leaves the presets as they were. `None` when
    /// the edit changes nothing.
    fn edit(
        &self,
        edit: impl FnOnce(&mut Vec<Preset>) -> Result<(), Refusal>,
    ) -> Result<Option<Arc<Presets>>, Refusal> {
        self.try_update(|presets| {
            edit(&mut presets.presets)?;
            let list = std::mem::take(&mut presets.presets);
            presets.presets = valid(list).map_err(|e| Refusal(StatusCode::BAD_REQUEST, e))?;
            Ok(())
        })
    }
}

fn answer(presets: &Presets) -> Response {
    Json(json!({ "presets": presets.presets })).into_response()
}

pub(crate) async fn get(State(store): State<Arc<Store>>) -> Response {
    answer(&store.get())
}

async fn change(
    store: Arc<Store>,
    edit: impl FnOnce(&mut Vec<Preset>) -> Result<(), Refusal> + Send + 'static,
) -> Response {
    let shared = Arc::clone(&store);
    let edited = storage::blocking(move || Ok(shared.edit(edit))).await;
    match edited {
        Ok(Ok(Some(presets))) => events::changed(answer(&presets), vec!["presets"]),
        Ok(Ok(None)) => answer(&store.get()),
        Ok(Err(Refusal(status, error))) => refuse(status, &error),
        Err(e) => refuse(StatusCode::INTERNAL_SERVER_ERROR, &e.to_string()),
    }
}

pub(crate) async fn add(
    State(store): State<Arc<Store>>,
    Json(mut preset): Json<Preset>,
) -> Response {
    preset.id = String::new();
    change(store, move |list| {
        list.push(preset);
        Ok(())
    })
    .await
}

pub(crate) async fn replace(
    State(store): State<Arc<Store>>,
    AxumPath(id): AxumPath<String>,
    Json(mut preset): Json<Preset>,
) -> Response {
    change(store, move |list| {
        let slot = list
            .iter_mut()
            .find(|kept| kept.id == id)
            .ok_or_else(|| missing(&id))?;
        preset.id = id;
        *slot = preset;
        Ok(())
    })
    .await
}

pub(crate) async fn remove(
    State(store): State<Arc<Store>>,
    AxumPath(id): AxumPath<String>,
) -> Response {
    change(store, move |list| {
        let at = place(list, &id)?;
        list.remove(at);
        Ok(())
    })
    .await
}

#[cfg(test)]
mod tests;
