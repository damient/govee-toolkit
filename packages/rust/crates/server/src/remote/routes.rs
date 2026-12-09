//! `/api/remote`. Only a client on this machine reads or changes it: an
//! action id is enough to run the action. No route answers the key.

use std::sync::Arc;

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post, put};
use axum::{Extension, Json, Router};
use serde::{Deserialize, Deserializer};
use serde_json::json;

use super::Remote;
use super::action::{self, Action, Settings};
use crate::share::Local;
use crate::store::Refusal;
use crate::{events, refuse, storage};

const AREA: &str = "remote";

/// The last characters of the key, so that the page can tell two keys apart.
const KEY_END: usize = 4;

fn answer(remote: &Remote) -> Response {
    let settings = remote.settings();
    let key = settings.key.as_deref().map(|key| {
        let start = key.len().saturating_sub(KEY_END);
        key.get(start..).unwrap_or_default().to_owned()
    });
    Json(json!({
        "enabled": settings.enabled,
        "studio_id": settings.studio_id,
        "key_saved": key.is_some(),
        "key_end": key,
        "relay": settings.relay(),
        "verified": settings.verified,
        "single": settings.single,
        "pause": settings.pause,
        "status": remote.status(),
        "actions": settings.actions,
    }))
    .into_response()
}

fn forbidden(local: Local) -> Option<Response> {
    (!local.0).then(|| {
        refuse(
            StatusCode::FORBIDDEN,
            "only this computer can see or change remote access",
        )
    })
}

/// `restart` opens the link again after a change of the link settings.
async fn write(
    remote: Arc<Remote>,
    restart: bool,
    change: impl FnOnce(&mut Settings) -> Result<(), Refusal> + Send + 'static,
) -> Response {
    let store = Arc::clone(&remote.store);
    let written = storage::blocking(move || {
        store.try_update(|server| {
            let settings = &mut server.settings.remote;
            change(settings)?;
            action::check(settings).map_err(|e| Refusal(StatusCode::BAD_REQUEST, e))
        })
    })
    .await;
    match written {
        Ok(None) => answer(&remote),
        Ok(Some(_)) => {
            if restart {
                remote.restart();
            } else {
                remote.tidy();
            }
            events::changed(answer(&remote), vec![AREA])
        }
        Err(Refusal(status, error)) => refuse(status, &error),
    }
}

async fn read(State(remote): State<Arc<Remote>>, Extension(local): Extension<Local>) -> Response {
    forbidden(local).unwrap_or_else(|| answer(&remote))
}

/// A field that is present and `null` clears the value.
#[expect(clippy::option_option, reason = "an absent field keeps the value")]
fn present<'de, D: Deserializer<'de>>(d: D) -> Result<Option<Option<String>>, D::Error> {
    Option::<String>::deserialize(d).map(Some)
}

#[expect(clippy::option_option, reason = "an absent field keeps the value")]
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Link {
    #[serde(default)]
    enabled: Option<bool>,
    #[serde(default)]
    single: Option<bool>,
    #[serde(default)]
    pause: Option<u32>,
    #[serde(default, deserialize_with = "present")]
    studio_id: Option<Option<String>>,
    #[serde(default, deserialize_with = "present")]
    key: Option<Option<String>>,
    #[serde(default, deserialize_with = "present")]
    relay: Option<Option<String>>,
}

async fn link(
    State(remote): State<Arc<Remote>>,
    Extension(local): Extension<Local>,
    Json(body): Json<Link>,
) -> Response {
    if let Some(refused) = forbidden(local) {
        return refused;
    }
    write(remote, true, move |settings| {
        let trim = |value: Option<String>| {
            value
                .map(|text| text.trim().to_owned())
                .filter(|text| !text.is_empty())
        };
        if let Some(enabled) = body.enabled {
            settings.enabled = enabled;
        }
        if let Some(single) = body.single {
            settings.single = single;
        }
        if let Some(pause) = body.pause {
            settings.pause = pause;
        }
        let before = (settings.studio_id.clone(), settings.key.clone());
        if let Some(id) = body.studio_id {
            settings.studio_id = trim(id);
        }
        if let Some(key) = body.key {
            settings.key = trim(key);
        }
        if (settings.studio_id.clone(), settings.key.clone()) != before {
            settings.verified = false;
        }
        if let Some(relay) = body.relay {
            settings.relay = trim(relay);
        }
        Ok(())
    })
    .await
}

fn missing(id: &str) -> Refusal {
    Refusal(StatusCode::NOT_FOUND, format!("there is no action `{id}`"))
}

fn slot<'a>(settings: &'a mut Settings, id: &str) -> Result<&'a mut Action, Refusal> {
    settings
        .actions
        .iter_mut()
        .find(|action| action.id == id)
        .ok_or_else(|| missing(id))
}

fn new_id() -> String {
    uuid::Uuid::new_v4().to_string()
}

async fn add(
    State(remote): State<Arc<Remote>>,
    Extension(local): Extension<Local>,
    Json(mut action): Json<Action>,
) -> Response {
    if let Some(refused) = forbidden(local) {
        return refused;
    }
    action.id = new_id();
    write(remote, false, move |settings| {
        settings.actions.push(action);
        Ok(())
    })
    .await
}

async fn replace(
    State(remote): State<Arc<Remote>>,
    Extension(local): Extension<Local>,
    Path(id): Path<String>,
    Json(mut action): Json<Action>,
) -> Response {
    if let Some(refused) = forbidden(local) {
        return refused;
    }
    write(remote, false, move |settings| {
        let kept = slot(settings, &id)?;
        action.id = id;
        *kept = action;
        Ok(())
    })
    .await
}

async fn remove(
    State(remote): State<Arc<Remote>>,
    Extension(local): Extension<Local>,
    Path(id): Path<String>,
) -> Response {
    if let Some(refused) = forbidden(local) {
        return refused;
    }
    write(remote, false, move |settings| {
        slot(settings, &id)?;
        settings.actions.retain(|action| action.id != id);
        Ok(())
    })
    .await
}

pub(crate) fn routes(remote: Arc<Remote>) -> Router {
    Router::new()
        .route("/remote", get(read).put(link))
        .route("/remote/actions", post(add))
        .route("/remote/actions/{id}", put(replace).delete(remove))
        .with_state(remote)
}
