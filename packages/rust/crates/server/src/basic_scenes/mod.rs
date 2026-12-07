//! `basic-scenes.json` and `/api/basic-scenes`. A basic scene holds the state
//! of some lights and an optional track. Studio applies it: the server keeps
//! the list, so every client shows the same one.

use std::sync::Arc;

use axum::Json;
use axum::extract::State;
use axum::response::{IntoResponse, Response};
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::store::{Checked, Entry, JsonStore, Listed, Refusal, read_list, slot, version, written};
use crate::studio::Hex;
use crate::work::is_id;

pub(crate) const VERSION: &str = "0.1.0";
const SCENES: usize = 256;
/// More than the lights of a home.
const LIGHTS: usize = 512;
const DEVICE_MAX: usize = 128;
/// More than the LED count of a device file.
const CELLS_MAX: usize = 1024;
/// Wider than the white range of a device file.
const KELVIN: std::ops::RangeInclusive<u16> = 1000..=12000;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct BasicScenes {
    version: String,
    scenes: Vec<BasicScene>,
    /// The scene that a client played last. A delete of that scene clears it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    active: Option<String>,
}

impl Default for BasicScenes {
    fn default() -> Self {
        Self {
            version: VERSION.to_owned(),
            scenes: Vec::new(),
            active: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct BasicScene {
    #[serde(default)]
    id: String,
    name: String,
    /// The room that Home showed, or `None` for every light.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    room: Option<String>,
    /// The track id. The track plays alone, and the lights keep their state
    /// when it ends.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    track: Option<String>,
    /// The track starts again at its end.
    #[serde(default)]
    repeat: bool,
    /// Home shows the scene.
    #[serde(default)]
    favorite: bool,
    lights: Vec<LightState>,
}

/// A field is `None` when the light did not report it. A light with no
/// `on` did not answer at the save: Studio sends it nothing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct LightState {
    device: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    on: Option<bool>,
    /// In the brightness range of the light, which is a percentage on every
    /// unit seen so far.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    brightness: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    color: Option<Hex>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    kelvin: Option<u16>,
    /// One color per LED: the drawing that Studio showed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    drawing: Option<Vec<Hex>>,
}

impl Checked for BasicScenes {
    fn checked(mut self) -> Result<Self, String> {
        version(&self.version, VERSION, "basic scenes")?;
        let scenes = read_list(std::mem::take(&mut self.scenes))?;
        let active = self
            .active
            .filter(|id| scenes.iter().any(|scene| &scene.id == id));
        Ok(Self {
            scenes,
            active,
            ..Self::default()
        })
    }
}

impl Listed for BasicScenes {
    type Entry = BasicScene;
    const AREA: &'static str = "basic-scenes";

    fn entries(&mut self) -> &mut Vec<BasicScene> {
        &mut self.scenes
    }

    fn answer(&self) -> Response {
        Json(json!({ "scenes": self.scenes, "active": self.active })).into_response()
    }

    fn tidy(&mut self) {
        let kept = &self.scenes;
        self.active = self
            .active
            .take()
            .filter(|id| kept.iter().any(|scene| &scene.id == id));
    }
}

impl Entry for BasicScene {
    const PREFIX: &'static str = "scene-";
    const MAX: usize = SCENES;
    const NOUN: &'static str = "scene";
    const ONE: &'static str = "basic scene";
    const PLURAL: &'static str = "basic scenes";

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
        if let Some(track) = &self.track
            && !is_id(track)
        {
            return Err(format!("`{track}` is not a track id"));
        }
        if self.repeat && self.track.is_none() {
            return Err(format!("`{name}` repeats and has no track"));
        }
        lights(&self.lights, name)
    }
}

fn lights(lights: &[LightState], name: &str) -> Result<(), String> {
    if lights.is_empty() || lights.len() > LIGHTS {
        return Err(format!("`{name}` has more than {LIGHTS} lights or none"));
    }
    for (at, light) in lights.iter().enumerate() {
        let device = &light.device;
        if device.is_empty() || device.len() > DEVICE_MAX || device.chars().any(char::is_control) {
            return Err(format!("`{name}` has a light with no valid device id"));
        }
        if lights.iter().take(at).any(|kept| &kept.device == device) {
            return Err(format!("`{name}` holds `{device}` twice"));
        }
        if light.brightness.is_some_and(|level| level > 100) {
            return Err(format!(
                "`{name}` has a brightness above 100 % for `{device}`"
            ));
        }
        if light.kelvin.is_some_and(|kelvin| !KELVIN.contains(&kelvin)) {
            return Err(format!(
                "`{name}` has a white outside {} to {} K for `{device}`",
                KELVIN.start(),
                KELVIN.end()
            ));
        }
        if light
            .drawing
            .as_ref()
            .is_some_and(|cells| !(1..=CELLS_MAX).contains(&cells.len()))
        {
            return Err(format!(
                "`{name}` has a drawing of more than {CELLS_MAX} cells or none for `{device}`"
            ));
        }
    }
    Ok(())
}

pub(crate) type Store = JsonStore<BasicScenes>;

impl Store {
    /// `None` clears the active scene.
    fn activate(&self, id: Option<String>) -> Result<Option<Arc<BasicScenes>>, Refusal> {
        self.try_update(|scenes| {
            if let Some(id) = &id {
                slot(&mut scenes.scenes, id)?;
            }
            scenes.active = id;
            Ok(())
        })
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Active {
    /// `null` clears the active scene.
    id: Option<String>,
}

/// 404 for an id that names no scene.
pub(crate) async fn activate(
    State(store): State<Arc<Store>>,
    Json(Active { id }): Json<Active>,
) -> Response {
    let shared = Arc::clone(&store);
    written(store, move || shared.activate(id)).await
}

#[cfg(test)]
mod tests;
