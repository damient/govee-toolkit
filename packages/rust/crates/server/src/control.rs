use std::sync::Arc;

use axum::extract::{Path, State};
use axum::http::HeaderMap;
use axum::response::{IntoResponse, Response};
use axum::{Extension, Json};
use govee_toolkit::{DeviceId, Supported};
use serde_json::json;

use crate::apply;
use crate::devices::{MODE, Sdk};
use crate::events::{self, Events};
use crate::fault::failed;
use crate::shown::Look;

/// `brightness_range` is `null` when the mode that answered has none. The first
/// call for a device that no transport knows scans until the device answers.
/// A device that does not answer gets `200` and `online: false`.
/// [`events::SHARE`] publishes a `status` event for a device that answers.
pub(crate) async fn status(
    State(sdk): State<Arc<Sdk>>,
    Extension(events): Extension<Events>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Response {
    let mut answer = ask(&sdk, &id).await;
    // A catalog update or a reload closes the SDK that the request holds. The
    // next `get` gives the SDK that replaces it.
    if answer
        .as_ref()
        .is_err_and(|error| error.code() == "released")
    {
        answer = ask(&sdk, &id).await;
    }
    match answer {
        Ok((status, supported, features)) => {
            let mut record = status.to_json();
            if let Some(fields) = record.as_object_mut() {
                fields.insert("online".to_owned(), json!(true));
                fields.insert("brightness_range".to_owned(), json!(supported.brightness));
                fields.insert("features".to_owned(), features);
                let device = DeviceId::new(&id);
                Look::fields(sdk.shown().get(&device).as_ref(), fields);
                sdk.fades().status(&device, fields);
            }
            if headers.contains_key(events::SHARE) {
                let mut event = record.clone();
                if let Some(fields) = event.as_object_mut() {
                    fields.insert("id".to_owned(), json!(id));
                }
                events.publish("status", event, events::client(&headers));
            }
            Json(record).into_response()
        }
        Err(error) if error.is_offline() => Json(json!({
            "online": false,
            "reason": error.to_string(),
            "code": error.code(),
        }))
        .into_response(),
        Err(error) => failed(&error),
    }
}

async fn ask(
    sdk: &Sdk,
    id: &str,
) -> govee_toolkit::Result<(govee_toolkit::DeviceStatus, Supported, serde_json::Value)> {
    let govee = sdk.get().await?;
    let handle = govee.device(&DeviceId::new(id), Some(MODE))?;
    handle.ensure_known().await?;
    let call = handle.resolve()?;
    let supported = Supported::of(call.spec(), call.mode());
    let features = apply::features(&supported, &call.spec().sku);
    Ok((call.status().await?, supported, features))
}
