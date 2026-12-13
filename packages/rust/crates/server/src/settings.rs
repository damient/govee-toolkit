//! `/api/settings`. Every client that the server admits can change the
//! settings. `server` is read-only.

use std::path::PathBuf;
use std::sync::Arc;

use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::{Extension, Json, Router};
use serde_json::{Value, json};

use crate::share::Local;
use crate::studio::{Store, StudioSettings};
use crate::work::Folder;
use crate::{Options, events, refuse, server, storage};

#[derive(Debug, Clone)]
pub(crate) struct Desktop(pub(crate) Option<String>);

const WORK_FOLDER: &str = "work_folder";

/// `GOVEE_NO_UPDATE_CHECK` at build time turns off the update check of Studio.
/// A value other than empty, `0` or `false` turns it off.
fn updates() -> bool {
    !matches!(
        option_env!("GOVEE_NO_UPDATE_CHECK"),
        Some(value) if !value.is_empty() && value != "0" && value != "false"
    )
}

/// Kept in `server.json`: it changes what the server sends to the lights.
const TRANSITION: &str = "transition_ms";

fn answer(
    settings: StudioSettings,
    transition: u16,
    desktop: &Desktop,
    folder: &Folder,
    local: Local,
) -> Response {
    let mut value = serde_json::to_value(settings).unwrap_or_default();
    if let Value::Object(fields) = &mut value {
        fields.insert(WORK_FOLDER.to_owned(), json!(folder.path()));
        fields.insert(TRANSITION.to_owned(), json!(transition));
        fields.insert(
            "server".to_owned(),
            json!({
                "version": env!("CARGO_PKG_VERSION"),
                "sdk": govee_toolkit::VERSION,
                "desktop": desktop.0,
                "os": std::env::consts::OS,
                "local": local.0,
                "updates": updates(),
                "https": crate::tls::port().ok().flatten(),
            }),
        );
    }
    Json(value).into_response()
}

pub(crate) async fn get(
    State(store): State<Arc<Store>>,
    Extension(desktop): Extension<Desktop>,
    Extension(folder): Extension<Arc<Folder>>,
    Extension(local): Extension<Local>,
    Extension(server): Extension<Arc<server::Store>>,
) -> Response {
    answer(
        store.get().studio.settings.clone(),
        server.get().settings.transition_ms,
        &desktop,
        &folder,
        local,
    )
}

fn transition(value: &Value) -> Result<u16, String> {
    value
        .as_u64()
        .and_then(|ms| u16::try_from(ms).ok())
        .filter(|ms| *ms <= crate::fade::MAX_MS)
        .ok_or_else(|| format!("`{TRANSITION}` must be 0 to {} ms", crate::fade::MAX_MS))
}

fn work_folder(value: Value) -> Result<Option<PathBuf>, String> {
    match value {
        Value::Null => Ok(None),
        Value::String(text) if PathBuf::from(&text).is_absolute() => Ok(Some(text.into())),
        _ => Err("`work_folder` must be an absolute path or null".to_owned()),
    }
}

pub(crate) async fn put(
    State(store): State<Arc<Store>>,
    Extension(desktop): Extension<Desktop>,
    Extension(folder): Extension<Arc<Folder>>,
    Extension(local): Extension<Local>,
    Extension(server): Extension<Arc<server::Store>>,
    Json(body): Json<Value>,
) -> Response {
    let Value::Object(mut changes) = body else {
        return refuse(StatusCode::BAD_REQUEST, "expected an object");
    };
    let work = match changes.remove(WORK_FOLDER) {
        None => None,
        Some(value) => match work_folder(value) {
            Ok(path) => Some(path),
            Err(error) => return refuse(StatusCode::BAD_REQUEST, &error),
        },
    };
    let transition = match changes.remove(TRANSITION).as_ref().map(transition) {
        None => None,
        Some(Ok(ms)) => Some(ms),
        Some(Err(error)) => return refuse(StatusCode::BAD_REQUEST, &error),
    };
    let mut merged = match serde_json::to_value(&store.get().studio.settings) {
        Ok(Value::Object(current)) => current,
        _ => serde_json::Map::new(),
    };
    merged.extend(changes);
    let prefs: StudioSettings = match serde_json::from_value(Value::Object(merged)) {
        Ok(prefs) => prefs,
        Err(e) => return refuse(StatusCode::BAD_REQUEST, &e.to_string()),
    };
    let before = folder.path();
    let saved = storage::blocking(move || {
        if let Some(path) = work {
            server.update(|server| server.settings.work_folder = path)?;
        }
        if let Some(ms) = transition {
            server.update(|server| server.settings.transition_ms = ms)?;
        }
        let ms = server.get().settings.transition_ms;
        store
            .update(|studio| studio.studio.settings = prefs)
            .map(|studio| (studio, ms))
    });
    match saved.await {
        Ok((studio, ms)) => {
            let response = answer(studio.studio.settings.clone(), ms, &desktop, &folder, local);
            let moved = folder.path() != before;
            events::changed(response, if moved { vec!["library"] } else { vec![] })
        }
        Err(e) => refuse(StatusCode::INTERNAL_SERVER_ERROR, &e.to_string()),
    }
}

pub(crate) fn routes(
    options: &Options,
    folder: &Arc<Folder>,
    server: &Arc<server::Store>,
    store: Arc<Store>,
) -> Router {
    Router::new()
        .route("/settings", axum::routing::get(get).put(put))
        .layer(Extension(Desktop(options.desktop.clone())))
        .layer(Extension(Arc::clone(folder)))
        .layer(Extension(Arc::clone(server)))
        .with_state(store)
}
