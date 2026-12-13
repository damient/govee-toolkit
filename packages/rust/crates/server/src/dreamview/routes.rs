//! The routes of `/api/dreamview`.

use std::io;
use std::sync::Arc;

use axum::body::Bytes;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::{Map, Value, json};

use super::DreamView;
use super::settings::{Mode, Settings};
use super::source::{Access, AudioDevice, CaptureError, Permission, Sources};
use crate::{events, refuse, storage};

async fn status(State(dreamview): State<Arc<DreamView>>) -> Response {
    Json(dreamview.status().await).into_response()
}

async fn settings(State(dreamview): State<Arc<DreamView>>) -> Response {
    Json(&*dreamview.settings.get()).into_response()
}

/// 400 names the first field that is not valid.
async fn put_settings(State(dreamview): State<Arc<DreamView>>, body: Bytes) -> Response {
    let settings: Settings = match serde_json::from_slice(&body) {
        Ok(settings) => settings,
        Err(error) => return refuse(StatusCode::BAD_REQUEST, &error.to_string()),
    };
    if let Err(error) = settings.check() {
        return refuse(StatusCode::BAD_REQUEST, &error);
    }
    let store = Arc::clone(&dreamview.settings);
    let saved = storage::blocking(move || store.changed(|kept| *kept = settings)).await;
    match saved {
        Ok(Some(settings)) => events::changed(Json(&*settings).into_response(), vec!["dreamview"]),
        Ok(None) => Json(&*dreamview.settings.get()).into_response(),
        Err(error) => refuse(StatusCode::INTERNAL_SERVER_ERROR, &error.to_string()),
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Start {
    mode: Mode,
}

async fn start(State(dreamview): State<Arc<DreamView>>, body: Bytes) -> Response {
    let start: Start = match serde_json::from_slice(&body) {
        Ok(start) => start,
        Err(error) => return refuse(StatusCode::BAD_REQUEST, &error.to_string()),
    };
    Json(dreamview.start(start.mode).await).into_response()
}

async fn stop(State(dreamview): State<Arc<DreamView>>) -> Response {
    Json(dreamview.stop().await).into_response()
}

fn listed<T: serde::Serialize>(
    found: Result<Vec<T>, CaptureError>,
    name: &str,
    faults: &mut Map<String, Value>,
) -> Value {
    match found {
        Ok(list) => json!(list),
        Err(error) => {
            faults.insert(name.to_owned(), json!(error.message));
            json!([])
        }
    }
}

async fn sources(State(dreamview): State<Arc<DreamView>>) -> Response {
    let sources = Arc::clone(&dreamview.sources);
    let found = storage::blocking::<_, io::Error>(move || {
        let mut faults = Map::new();
        let displays = listed(sources.displays(), "displays", &mut faults);
        let outputs = listed::<AudioDevice>(sources.outputs(), "outputs", &mut faults);
        let inputs = listed::<AudioDevice>(sources.inputs(), "inputs", &mut faults);
        Ok(json!({ "displays": displays, "outputs": outputs, "inputs": inputs, "faults": faults }))
    });
    match found.await {
        Ok(body) => Json(body).into_response(),
        Err(error) => refuse(StatusCode::INTERNAL_SERVER_ERROR, &error.to_string()),
    }
}

fn accesses(sources: &dyn Sources) -> Value {
    let all: [(&str, Access); 3] = [
        ("screen", sources.screen_access()),
        ("microphone", sources.microphone_access()),
        ("system_audio", sources.system_audio_access()),
    ];
    json!(
        all.into_iter()
            .collect::<std::collections::BTreeMap<_, _>>()
    )
}

async fn permissions(State(dreamview): State<Arc<DreamView>>) -> Response {
    let sources = Arc::clone(&dreamview.sources);
    let read = storage::blocking::<_, io::Error>(move || Ok(accesses(&*sources)));
    match read.await {
        Ok(body) => Json(body).into_response(),
        Err(error) => refuse(StatusCode::INTERNAL_SERVER_ERROR, &error.to_string()),
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    kind: Permission,
}

/// Answers when the user closes the dialog of the system.
async fn request(State(dreamview): State<Arc<DreamView>>, body: Bytes) -> Response {
    let asked: Request = match serde_json::from_slice(&body) {
        Ok(asked) => asked,
        Err(error) => return refuse(StatusCode::BAD_REQUEST, &error.to_string()),
    };
    let sources = Arc::clone(&dreamview.sources);
    let answered = storage::blocking::<_, io::Error>(move || {
        match asked.kind {
            Permission::Screen => sources.request_screen_access(),
            Permission::Microphone => sources.request_microphone_access(),
            Permission::SystemAudio => sources.request_system_audio_access(),
        };
        Ok(accesses(&*sources))
    });
    match answered.await {
        Ok(body) => Json(body).into_response(),
        Err(error) => refuse(StatusCode::INTERNAL_SERVER_ERROR, &error.to_string()),
    }
}

pub(crate) fn routes(dreamview: Arc<DreamView>) -> Router {
    Router::new()
        .route("/dreamview", get(status))
        .route("/dreamview/settings", get(settings).put(put_settings))
        .route("/dreamview/start", post(start))
        .route("/dreamview/stop", post(stop))
        .route("/dreamview/sources", get(sources))
        .route("/dreamview/permissions", get(permissions))
        .route("/dreamview/permissions/request", post(request))
        .route("/dreamview/preview", get(super::preview::upgrade))
        .route("/dreamview/screen", get(super::browser::upgrade))
        .with_state(dreamview)
}
