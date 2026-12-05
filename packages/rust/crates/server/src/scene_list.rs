//! The scene library of a light, from the cache of the SDK. A library older
//! than [`FRESH`] stays in use while a fetch runs in the background.

use std::collections::HashSet;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, SystemTime};

use axum::extract::{Path, State};
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::{Extension, Json};
use govee_toolkit::codec::Device;
use govee_toolkit::{DeviceId, Mode, Scene, Supported, scene_tones, scenes};
use serde_json::{Value, json};

use crate::devices::{MODE, Sdk};
use crate::fault::failed;

const FRESH: Duration = Duration::from_secs(7 * 24 * 60 * 60);

/// The models whose library a fetch is writing.
#[derive(Default)]
pub(crate) struct Fetches {
    busy: Mutex<HashSet<String>>,
}

impl Fetches {
    fn take(&self, sku: &str) -> bool {
        self.busy
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(sku.to_owned())
    }

    fn give(&self, sku: &str) {
        self.busy
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(sku);
    }
}

/// `true` when the library has no time or is older than [`FRESH`]. A time in
/// the future counts as fresh.
fn stale(fetched: Option<SystemTime>, now: SystemTime) -> bool {
    fetched.is_none_or(|at| now.duration_since(at).is_ok_and(|age| age > FRESH))
}

/// A failed fetch keeps the cached library: the list is empty only when the
/// cache holds none.
#[cfg(feature = "cloud")]
async fn fetch(fetches: &Fetches, sku: &str) -> Option<Vec<Scene>> {
    if !fetches.take(sku) {
        return None;
    }
    let answer = scenes::fetch(sku).await;
    fetches.give(sku);
    answer.ok()
}

#[cfg(not(feature = "cloud"))]
async fn fetch(_: &Fetches, _: &str) -> Option<Vec<Scene>> {
    None
}

async fn cached(sku: &str) -> (Option<Vec<Scene>>, Option<SystemTime>) {
    let sku = sku.to_owned();
    tokio::task::spawn_blocking(move || {
        let at = scenes::fetched_at(&sku).ok().flatten();
        (scenes::load(&sku).ok(), at)
    })
    .await
    .unwrap_or((None, None))
}

/// The library of `sku`. Without a cache, the request waits for the fetch.
/// With a stale cache, the fetch runs in the background.
async fn library(fetches: &Arc<Fetches>, sku: &str) -> Vec<Scene> {
    let (held, at) = cached(sku).await;
    let Some(held) = held else {
        return fetch(fetches, sku).await.unwrap_or_default();
    };
    if stale(at, SystemTime::now()) {
        let fetches = Arc::clone(fetches);
        let sku = sku.to_owned();
        tokio::spawn(async move { fetch(&fetches, &sku).await });
    }
    held
}

fn hex([r, g, b]: [u8; 3]) -> String {
    format!("#{r:02x}{g:02x}{b:02x}")
}

/// `tones` is left out for a scene that has no color choice.
fn entry(device: &Device, mode: Mode, scene: &Scene) -> Value {
    let mut entry = json!({ "name": scene.name, "category": scene.category, "code": scene.code });
    let tones: Vec<Value> = scene_tones(device, mode, scene)
        .iter()
        .map(|tone| json!({ "hue": tone.hue, "colors": tone.colors.iter().copied().map(hex).collect::<Vec<_>>() }))
        .collect();
    if let (false, Some(fields)) = (tones.is_empty(), entry.as_object_mut()) {
        fields.insert("tones".to_owned(), Value::Array(tones));
    }
    entry
}

/// The model of the light `id`, its device file, and what it supports on
/// [`MODE`].
async fn resolve(sdk: &Sdk, id: &str) -> govee_toolkit::Result<(String, Device, Supported)> {
    let govee = sdk.get().await?;
    let handle = govee.device(&DeviceId::new(id), Some(MODE))?;
    handle.ensure_known().await?;
    let call = handle.resolve()?;
    let supported = Supported::of(call.spec(), call.mode());
    Ok((call.sku().to_owned(), call.spec().clone(), supported))
}

/// The scenes of the library that the light plays on [`MODE`], in the order
/// of the library. A library that cannot load or fetch gives an empty list.
pub(crate) async fn list(
    State(sdk): State<Arc<Sdk>>,
    Extension(fetches): Extension<Arc<Fetches>>,
    Path(id): Path<String>,
) -> Response {
    let (sku, device, supported) = match resolve(&sdk, &id).await {
        Ok(found) => found,
        Err(error) => return failed(&error),
    };
    if supported.scene.is_empty() && !supported.scene_builtin {
        return Json(json!({ "scenes": [] })).into_response();
    }
    let scenes: Vec<Value> = library(&fetches, &sku)
        .await
        .iter()
        .filter(|scene| supported.plays(scene))
        .map(|scene| entry(&device, MODE, scene))
        .collect();
    Json(json!({ "scenes": scenes })).into_response()
}

#[cfg(feature = "cloud")]
async fn icon_bytes(url: String) -> Option<Vec<u8>> {
    scenes::fetch_icon(&url).await.ok()
}

#[cfg(not(feature = "cloud"))]
async fn icon_bytes(url: String) -> Option<Vec<u8>> {
    tokio::task::spawn_blocking(move || scenes::cached_icon(&url))
        .await
        .ok()?
        .ok()
        .flatten()
}

/// The icon of the scene `code`, from the cache, or else fetched. A scene
/// with no icon, and an icon that cannot load, get 404.
pub(crate) async fn icon(
    State(sdk): State<Arc<Sdk>>,
    Path((id, code)): Path<(String, u16)>,
) -> Response {
    let sku = match resolve(&sdk, &id).await {
        Ok((sku, ..)) => sku,
        Err(error) => return failed(&error),
    };
    let url = tokio::task::spawn_blocking(move || scenes::icon_url(&sku, code))
        .await
        .ok()
        .and_then(Result::ok)
        .flatten();
    let bytes = match url {
        Some(url) => icon_bytes(url).await,
        None => None,
    };
    let Some((bytes, kind)) = bytes.and_then(|b| scenes::image_type(&b).map(|k| (b, k))) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    (
        [
            (header::CONTENT_TYPE, kind),
            (header::CACHE_CONTROL, "max-age=604800"),
        ],
        bytes,
    )
        .into_response()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_library_is_stale_after_seven_days_or_without_a_time() {
        let now = SystemTime::UNIX_EPOCH + FRESH * 10;
        let day = Duration::from_secs(24 * 60 * 60);
        assert!(stale(None, now));
        assert!(!stale(Some(now - day * 6), now));
        assert!(stale(Some(now - day * 8), now));
        assert!(!stale(Some(now + day), now));
    }

    #[test]
    fn one_fetch_at_a_time_per_model() {
        let fetches = Fetches::default();
        assert!(fetches.take("H0000"));
        assert!(!fetches.take("H0000"));
        assert!(fetches.take("H0001"));
        fetches.give("H0000");
        assert!(fetches.take("H0000"));
    }
}
