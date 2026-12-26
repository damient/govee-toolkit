//! A library older than [`FRESH`] stays in use while a fetch runs.

#[cfg(feature = "cloud")]
use std::collections::HashSet;
use std::sync::Arc;
#[cfg(feature = "cloud")]
use std::sync::{Mutex, PoisonError};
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
use crate::studio::Hex;

const FRESH: Duration = Duration::from_secs(7 * 24 * 60 * 60);

/// The models whose library a fetch is writing.
#[derive(Default)]
pub(crate) struct Fetches {
    #[cfg(feature = "cloud")]
    busy: Mutex<HashSet<String>>,
}

#[cfg(feature = "cloud")]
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

/// A time in the future counts as fresh.
fn stale(fetched: Option<SystemTime>, now: SystemTime) -> bool {
    fetched.is_none_or(|at| now.duration_since(at).is_ok_and(|age| age > FRESH))
}

/// `None` when the fetch fails or when another fetch of `sku` runs.
#[cfg(feature = "cloud")]
async fn fetch(fetches: &Fetches, sku: &str) -> Option<Vec<Scene>> {
    if !fetches.take(sku) {
        return None;
    }
    let answer = scenes::fetch(sku).await;
    fetches.give(sku);
    answer.ok()
}

/// The library comes from the cloud API alone.
#[cfg(not(feature = "cloud"))]
#[expect(
    clippy::unused_async,
    reason = "the same signature as the `cloud` build"
)]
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

/// Without a cache, the request waits for the fetch.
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

fn entry(device: &Device, mode: Mode, scene: &Scene) -> Value {
    let mut entry = json!({ "name": scene.name, "category": scene.category, "code": scene.code });
    let tones: Vec<Value> = scene_tones(device, mode, scene)
        .iter()
        .map(|tone| json!({ "hue": tone.hue, "colors": tone.colors.iter().copied().map(Hex::from).collect::<Vec<_>>() }))
        .collect();
    if let (false, Some(fields)) = (tones.is_empty(), entry.as_object_mut()) {
        fields.insert("tones".to_owned(), Value::Array(tones));
    }
    entry
}

async fn resolve(sdk: &Sdk, id: &str) -> govee_toolkit::Result<(String, Device, Supported)> {
    sdk.read(|govee| async move {
        let handle = govee.device(&DeviceId::new(id), Some(MODE))?;
        handle.ensure_known().await?;
        let call = handle.resolve()?;
        let supported = Supported::of(call.spec(), call.mode());
        Ok((call.sku().to_owned(), call.spec().clone(), supported))
    })
    .await
}

/// A library that cannot load or fetch gives an empty list.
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

/// A scene with no icon, and an icon that cannot load, get 404.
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
    #[cfg(feature = "cloud")]
    fn one_fetch_at_a_time_per_model() {
        let fetches = Fetches::default();
        assert!(fetches.take("H0000"));
        assert!(!fetches.take("H0000"));
        assert!(fetches.take("H0001"));
        fetches.give("H0000");
        assert!(fetches.take("H0000"));
    }
}
