//! `/api/wifi`: the network that the server puts a light on. Every client can
//! read the network name. Only a client on this machine can change it. No
//! route answers the password.

use std::sync::Arc;

use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::{Extension, Json};
use serde::Deserialize;
use serde_json::json;

use crate::share::Local;
use crate::studio::{Store, Wifi};
use crate::{events, refuse, storage};

/// The bounds of the `ble` provisioning entries, in UTF-8 bytes.
const NETWORK_MAX: usize = 32;
const PASSWORD_MAX: usize = 63;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Body {
    network: String,
    #[serde(default)]
    password: String,
}

fn answer(wifi: Option<&Wifi>) -> Response {
    Json(json!({
        "network": wifi.map(|wifi| wifi.network.as_str()),
        "saved": wifi.is_some(),
    }))
    .into_response()
}

/// `None` when the credentials fit the provisioning entries.
pub(crate) fn invalid(network: &str, password: &str) -> Option<String> {
    if network.is_empty() || network.len() > NETWORK_MAX {
        return Some(format!("the network name takes 1 to {NETWORK_MAX} bytes"));
    }
    (password.len() > PASSWORD_MAX)
        .then(|| format!("the password takes {PASSWORD_MAX} bytes at most"))
}

pub(crate) async fn save(store: Arc<Store>, wifi: Option<Wifi>) -> std::io::Result<()> {
    storage::blocking(move || store.update(|studio| studio.server.settings.wifi = wifi))
        .await
        .map(drop)
}

pub(crate) async fn get(State(store): State<Arc<Store>>) -> Response {
    answer(store.get().server.settings.wifi.as_ref())
}

pub(crate) async fn put(
    State(store): State<Arc<Store>>,
    Extension(local): Extension<Local>,
    Json(body): Json<Body>,
) -> Response {
    if !local.0 {
        return refuse(
            StatusCode::FORBIDDEN,
            "only this computer can change the Wi-Fi",
        );
    }
    if let Some(error) = invalid(&body.network, &body.password) {
        return refuse(StatusCode::BAD_REQUEST, &error);
    }
    let wifi = Wifi {
        network: body.network,
        password: body.password,
    };
    stored(&store, Some(wifi)).await
}

pub(crate) async fn delete(
    State(store): State<Arc<Store>>,
    Extension(local): Extension<Local>,
) -> Response {
    if !local.0 {
        return refuse(
            StatusCode::FORBIDDEN,
            "only this computer can change the Wi-Fi",
        );
    }
    stored(&store, None).await
}

async fn stored(store: &Arc<Store>, wifi: Option<Wifi>) -> Response {
    if let Err(error) = save(Arc::clone(store), wifi).await {
        return refuse(StatusCode::INTERNAL_SERVER_ERROR, &error.to_string());
    }
    let response = answer(store.get().server.settings.wifi.as_ref());
    events::changed(response, vec!["wifi"])
}
