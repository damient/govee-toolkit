//! The scene library of a light, from the cache of the SDK. A library older
//! than [`FRESH`] stays in use while a fetch runs in the background.

use std::collections::HashSet;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, SystemTime};

use axum::extract::{Path, State};
use axum::response::{IntoResponse, Response};
use axum::{Extension, Json};
use govee_toolkit::{DeviceId, Scene, Supported, scenes};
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

fn entry(scene: &Scene) -> Value {
    json!({ "name": scene.name, "category": scene.category, "code": scene.code })
}

/// The scenes of the library that the light plays on [`MODE`], in the order
/// of the library. A library that cannot load or fetch gives an empty list.
pub(crate) async fn list(
    State(sdk): State<Arc<Sdk>>,
    Extension(fetches): Extension<Arc<Fetches>>,
    Path(id): Path<String>,
) -> Response {
    let resolved = async {
        let govee = sdk.get().await?;
        let handle = govee.device(&DeviceId::new(&id), Some(MODE))?;
        handle.ensure_known().await?;
        let call = handle.resolve()?;
        let supported = Supported::of(call.spec(), call.mode());
        Ok::<_, govee_toolkit::Error>((call.sku().to_owned(), supported))
    }
    .await;
    let (sku, supported) = match resolved {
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
        .map(entry)
        .collect();
    Json(json!({ "scenes": scenes })).into_response()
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
