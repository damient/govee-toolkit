//! `basic-scenes.json` and `/api/basic-scenes`. A basic scene holds the state
//! of some lights and an optional track. Studio applies it: the server keeps
//! the list, so every client shows the same one.

use std::sync::Arc;

use axum::Json;
use axum::extract::{Path as AxumPath, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::store::{Checked, JsonStore, NAME_MAX, last_id};
use crate::studio::Hex;
use crate::work::is_id;
use crate::{events, refuse, storage};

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
    fn checked(self) -> Result<Self, String> {
        if self.version != VERSION {
            return Err(format!(
                "the basic scenes have the version {}, which this server does not read: update govee-server",
                self.version
            ));
        }
        if self.scenes.iter().any(|scene| scene.id.is_empty()) {
            return Err("the basic scenes are not valid: a scene has no id".to_owned());
        }
        let scenes = valid(self.scenes)?;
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

fn valid(scenes: Vec<BasicScene>) -> Result<Vec<BasicScene>, String> {
    if scenes.len() > SCENES {
        return Err(format!("there are more than {SCENES} basic scenes"));
    }
    let mut next = last_id(scenes.iter().map(|scene| scene.id.as_str()), "scene-");
    let mut out: Vec<BasicScene> = Vec::with_capacity(scenes.len());
    for mut scene in scenes {
        let name = scene.name.trim().to_owned();
        if name.is_empty() || name.chars().count() > NAME_MAX || name.chars().any(char::is_control)
        {
            return Err(format!("a scene name has 1 to {NAME_MAX} characters"));
        }
        if let Some(track) = &scene.track
            && !is_id(track)
        {
            return Err(format!("`{track}` is not a track id"));
        }
        if scene.repeat && scene.track.is_none() {
            return Err(format!("`{name}` repeats and has no track"));
        }
        lights(&scene.lights, &name)?;
        let mut id = scene.id.trim().to_owned();
        if id.is_empty() {
            next += 1;
            id = format!("scene-{next}");
        }
        if out.iter().any(|kept| kept.id == id) {
            return Err(format!("two basic scenes have the id `{id}`"));
        }
        scene.id = id;
        scene.name = name;
        out.push(scene);
    }
    Ok(out)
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

#[derive(Debug)]
struct Refusal(StatusCode, String);

impl From<std::io::Error> for Refusal {
    fn from(error: std::io::Error) -> Self {
        Self(StatusCode::INTERNAL_SERVER_ERROR, error.to_string())
    }
}

fn slot<'a>(list: &'a mut [BasicScene], id: &str) -> Result<&'a mut BasicScene, Refusal> {
    list.iter_mut().find(|scene| scene.id == id).ok_or_else(|| {
        Refusal(
            StatusCode::NOT_FOUND,
            format!("there is no basic scene `{id}`"),
        )
    })
}

impl Store {
    fn edit(
        &self,
        edit: impl FnOnce(&mut Vec<BasicScene>) -> Result<(), Refusal>,
    ) -> Result<Option<Arc<BasicScenes>>, Refusal> {
        self.try_update(|scenes| {
            edit(&mut scenes.scenes)?;
            let list = std::mem::take(&mut scenes.scenes);
            scenes.scenes = valid(list).map_err(|e| Refusal(StatusCode::BAD_REQUEST, e))?;
            let kept = &scenes.scenes;
            scenes.active = scenes
                .active
                .take()
                .filter(|id| kept.iter().any(|scene| &scene.id == id));
            Ok(())
        })
    }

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

fn answer(scenes: &BasicScenes) -> Response {
    Json(json!({ "scenes": scenes.scenes, "active": scenes.active })).into_response()
}

pub(crate) async fn get(State(store): State<Arc<Store>>) -> Response {
    answer(&store.get())
}

async fn change(
    store: Arc<Store>,
    edit: impl FnOnce(&mut Vec<BasicScene>) -> Result<(), Refusal> + Send + 'static,
) -> Response {
    let shared = Arc::clone(&store);
    written(store, move || shared.edit(edit)).await
}

async fn written(
    store: Arc<Store>,
    write: impl FnOnce() -> Result<Option<Arc<BasicScenes>>, Refusal> + Send + 'static,
) -> Response {
    let edited = storage::blocking(move || Ok(write())).await;
    match edited {
        Ok(Ok(Some(scenes))) => events::changed(answer(&scenes), vec!["basic-scenes"]),
        Ok(Ok(None)) => answer(&store.get()),
        Ok(Err(Refusal(status, error))) => refuse(status, &error),
        Err(e) => refuse(StatusCode::INTERNAL_SERVER_ERROR, &e.to_string()),
    }
}

pub(crate) async fn add(
    State(store): State<Arc<Store>>,
    Json(mut scene): Json<BasicScene>,
) -> Response {
    scene.id = String::new();
    change(store, move |list| {
        list.push(scene);
        Ok(())
    })
    .await
}

pub(crate) async fn replace(
    State(store): State<Arc<Store>>,
    AxumPath(id): AxumPath<String>,
    Json(mut scene): Json<BasicScene>,
) -> Response {
    change(store, move |list| {
        let kept = slot(list, &id)?;
        scene.id = id;
        *kept = scene;
        Ok(())
    })
    .await
}

pub(crate) async fn remove(
    State(store): State<Arc<Store>>,
    AxumPath(id): AxumPath<String>,
) -> Response {
    change(store, move |list| {
        slot(list, &id)?;
        list.retain(|scene| scene.id != id);
        Ok(())
    })
    .await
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
