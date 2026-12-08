//! `/api/catalog`: the device catalog in use, and its update.
//!
//! The server installs the latest catalog release at start and once a day,
//! while `catalog_updates` is on in `server.json`. A new catalog closes the
//! SDK, and the next request starts it with the new catalog.

use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Extension, Json, Router};
use govee_toolkit::installed::{self, Installed};
use serde_json::{Value, json};

use crate::devices::Sdk;
use crate::share::Local;
use crate::{refuse, server, storage};

/// The first check waits for the start of the server to settle.
const FIRST: Duration = Duration::from_secs(30);
const EVERY: Duration = Duration::from_secs(24 * 60 * 60);

pub(crate) struct Updater {
    sdk: Arc<Sdk>,
    server: Arc<server::Store>,
    /// The catalog version that the SDK and the caches read.
    applied: Mutex<Option<String>>,
    last: Mutex<Option<Value>>,
}

pub(crate) fn routes(sdk: &Arc<Sdk>, server: &Arc<server::Store>, daily: bool) -> Router {
    let updater = Arc::new(Updater {
        sdk: Arc::clone(sdk),
        server: Arc::clone(server),
        applied: Mutex::new(
            installed::load()
                .ok()
                .and_then(|installed| installed.version().map(str::to_owned)),
        ),
        last: Mutex::new(None),
    });
    if daily {
        tokio::spawn(run(Arc::clone(&updater)));
    }
    Router::new()
        .route("/catalog", get(status).put(set))
        .route("/catalog/update", post(update))
        .with_state(updater)
}

async fn run(updater: Arc<Updater>) {
    tokio::time::sleep(FIRST).await;
    loop {
        if updater.server.get().settings.catalog_updates {
            updater.check().await;
        }
        tokio::time::sleep(EVERY).await;
    }
}

impl Updater {
    /// Installs the latest release, then applies the catalog in use when it
    /// changed. `govee catalog update` can change it too.
    async fn check(&self) -> Value {
        let at = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        let fetched = installed::update(installed::LATEST).await;
        let applied = self.apply().await;
        let version = applied.as_ref().ok().cloned().flatten();
        let error = fetched
            .err()
            .or_else(|| applied.err())
            .map(|error| error.to_string());
        let outcome = json!({ "at": at, "version": version, "error": error });
        *self.last.lock().unwrap_or_else(PoisonError::into_inner) = Some(outcome.clone());
        outcome
    }

    async fn apply(&self) -> govee_toolkit::Result<Option<String>> {
        let current = load().await?;
        let version = current.version().map(str::to_owned);
        let changed = {
            let mut applied = self.applied.lock().unwrap_or_else(PoisonError::into_inner);
            let changed = *applied != version;
            applied.clone_from(&version);
            changed
        };
        if changed {
            crate::facts::reload(current.catalog);
            crate::music::reload(current.music);
            self.sdk.restart().await;
        }
        Ok(version)
    }
}

async fn load() -> govee_toolkit::Result<Installed> {
    tokio::task::spawn_blocking(installed::load)
        .await
        .map_err(|e| govee_toolkit::Error::CatalogBundle {
            reason: e.to_string(),
        })?
}

fn answer(installed: &Installed, updater: &Updater) -> Value {
    let mut answer = installed.report();
    if let Value::Object(map) = &mut answer {
        map.insert(
            "auto".into(),
            updater.server.get().settings.catalog_updates.into(),
        );
        let last = updater
            .last
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        map.insert("last_check".into(), last.into());
    }
    answer
}

async fn status(State(updater): State<Arc<Updater>>) -> Response {
    match load().await {
        Ok(installed) => Json(answer(&installed, &updater)).into_response(),
        Err(error) => refuse(StatusCode::INTERNAL_SERVER_ERROR, &error.to_string()),
    }
}

/// Any client can ask for a check: a bundle installs only with its signature.
async fn update(State(updater): State<Arc<Updater>>) -> Response {
    let last = updater.check().await;
    if let Some(error) = last.get("error").and_then(Value::as_str) {
        return refuse(StatusCode::BAD_GATEWAY, error);
    }
    status(State(updater)).await
}

async fn set(
    State(updater): State<Arc<Updater>>,
    Extension(local): Extension<Local>,
    Json(body): Json<Value>,
) -> Response {
    if !local.0 {
        return refuse(
            StatusCode::FORBIDDEN,
            "only this computer can switch catalog updates",
        );
    }
    let Some(on) = body.get("auto").and_then(Value::as_bool) else {
        return refuse(
            StatusCode::BAD_REQUEST,
            "expected { \"auto\": true | false }",
        );
    };
    let store = Arc::clone(&updater.server);
    let saved =
        storage::blocking(move || store.update(|server| server.settings.catalog_updates = on));
    if let Err(error) = saved.await {
        return refuse(StatusCode::INTERNAL_SERVER_ERROR, &error.to_string());
    }
    status(State(updater)).await
}
