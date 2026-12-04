//! `POST /api/ble/{endpoint}/identify`: light a light that only `ble` reaches,
//! so that the user can tell it apart before the setup.

use std::sync::{Arc, Mutex};

use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use govee_toolkit::{DeviceId, Mode, Walk, WalkObserver};
use serde_json::json;

use crate::fault::failed;
use crate::refuse;
use crate::setup::Setup;

/// What the light answered to each command that it refused.
#[derive(Default)]
struct Refusals(Mutex<Vec<String>>);

impl WalkObserver for Refusals {
    fn lighting(&self, _id: &DeviceId) {}

    fn refused(&self, _id: &DeviceId, reason: &str) {
        if let Ok(mut reasons) = self.0.lock() {
            reasons.push(reason.to_owned());
        }
    }
}

/// Answers when the walk ends, after some seconds. A light that is in setup
/// holds the one connection of its radio, so a walk during a setup gets 409.
pub(crate) async fn identify(
    State(setup): State<Arc<Setup>>,
    Path(endpoint): Path<String>,
) -> Response {
    let Ok(_busy) = setup.busy.try_lock() else {
        return refuse(StatusCode::CONFLICT, "another light is in setup");
    };
    let walk = Walk {
        mode: Mode::Ble,
        ..Walk::default()
    };
    let refusals = Refusals::default();
    let report = async {
        let (_, govee) = setup.get().await?;
        govee.identify(Some(&[endpoint]), &walk, &refusals).await
    }
    .await;
    match report {
        Ok(report) => match report.summary("light") {
            None => Json(json!({})).into_response(),
            Some(line) => {
                let reasons = refusals.0.lock().map(|r| r.join("; ")).unwrap_or_default();
                refuse(
                    StatusCode::SERVICE_UNAVAILABLE,
                    &format!("{line}: {reasons}"),
                )
            }
        },
        Err(error) => failed(&error),
    }
}
