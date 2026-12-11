//! The loop of the engine: the ticks, and the events of `/api/events` that
//! tell it of a change by a user.

use std::sync::Arc;
use std::time::Duration;

use axum::Router;
use govee_toolkit::DeviceId;
use serde_json::Value;
use tokio::sync::broadcast::error::RecvError;

use super::engine::{Autopilot, Touch};
use super::hands::Taking;
use super::out::{AUTOPILOT, Out};
use crate::inproc::Api;

/// The engine works out the state of the room this often, and at once
/// after a change.
const TICK: Duration = Duration::from_secs(1);

impl Autopilot {
    /// An event of `/api/events`: a change of a light of the room by a
    /// user, or a change of the library.
    pub(super) fn heard(&self, text: &str) {
        let Ok(event) = serde_json::from_str::<Value>(text) else {
            return;
        };
        let field = |key: &str| event.get(key).and_then(Value::as_str);
        match field("kind") {
            Some("changed") if matches!(field("what"), Some("library" | "all")) => {
                self.lock().lengths = None;
            }
            Some("applied") if field("client") != Some(AUTOPILOT) => {
                let file = self.store.get();
                let Some(program) = file.active.as_ref().and_then(|a| file.program(&a.program))
                else {
                    return;
                };
                let room: Vec<DeviceId> = self.room(program).iter().map(DeviceId::new).collect();
                let lights: Vec<DeviceId> = event
                    .get("ids")
                    .and_then(Value::as_array)
                    .map(Vec::as_slice)
                    .unwrap_or_default()
                    .iter()
                    .filter_map(Value::as_str)
                    .map(DeviceId::new)
                    .filter(|id| room.contains(id))
                    .collect();
                if !lights.is_empty() {
                    let taking = Taking::of_event(&event, lights, self.now());
                    self.touched(field("client"), Touch::Lights(taking));
                }
            }
            _ => {}
        }
    }

    /// Runs the engine on the router in process, until the server stops.
    pub(crate) fn launch(self: &Arc<Self>, app: Router) {
        let engine = Arc::clone(self);
        tokio::spawn(async move {
            engine
                .drive(Api {
                    app,
                    client: AUTOPILOT,
                    origin: None,
                })
                .await;
        });
    }

    async fn drive(self: Arc<Self>, out: impl Out) {
        let mut events = self.events.subscribe();
        let mut ticks = tokio::time::interval(TICK);
        ticks.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        loop {
            tokio::select! {
                _ = ticks.tick() => {}
                () = self.wake.notified() => {}
                event = events.recv() => {
                    match event {
                        Ok(text) => self.heard(&text),
                        Err(RecvError::Lagged(_)) => {}
                        Err(RecvError::Closed) => return,
                    }
                    continue;
                }
            }
            self.tick(&out).await;
        }
    }
}
