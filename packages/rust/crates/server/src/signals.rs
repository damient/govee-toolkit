//! The signals that the server gives the desktop app.

use std::sync::Arc;

use axum::{Extension, Json};
use tokio::sync::watch;

/// Studio is past its welcome: `POST /api/welcomed`. The desktop app waits
/// for it before it shows the menu bar icon.
#[derive(Debug, Clone, Default)]
pub struct Welcomed(Arc<watch::Sender<bool>>);

impl Welcomed {
    /// Returns at once when the signal came before the call.
    pub async fn wait(&self) {
        // The sender lives in `self`, so the wait cannot fail.
        let _ = self.0.subscribe().wait_for(|done| *done).await;
    }

    // An axum handler is async.
    #[allow(clippy::unused_async, clippy::unused_async_trait_impl)]
    pub(crate) async fn signal(Extension(welcomed): Extension<Self>) -> Json<serde_json::Value> {
        welcomed.0.send_replace(true);
        Json(serde_json::json!({ "welcomed": true }))
    }
}

/// `true` while an Autopilot program runs. The desktop app keeps the
/// system awake for that time.
#[derive(Debug, Clone, Default)]
pub struct Awake(Arc<watch::Sender<bool>>);

impl Awake {
    /// Waits for a value other than `last`, and answers it.
    pub async fn changed(&self, last: bool) -> bool {
        let mut values = self.0.subscribe();
        // The sender lives in `self`, so the wait cannot fail.
        values
            .wait_for(|value| *value != last)
            .await
            .map_or(last, |value| *value)
    }

    pub(crate) fn set(&self, on: bool) {
        self.0.send_if_modified(|value| {
            let changed = *value != on;
            *value = on;
            changed
        });
    }
}
