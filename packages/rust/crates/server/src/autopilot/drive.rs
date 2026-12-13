//! The loop of the engine: the ticks, and the events of `/api/events` that
//! tell it of a change by a user.

use std::sync::Arc;
use std::time::Duration;

use axum::Router;
use govee_toolkit::DeviceId;
use serde_json::Value;
use tokio::sync::broadcast::error::RecvError;

use super::engine::Autopilot;
use super::hands::Taking;
use super::lane::Touch;
use super::out::{AUTOPILOT, Out};
use crate::inproc::{Api, running};

/// The engine works out the state of the room this often, and at once
/// after a change.
const TICK: Duration = Duration::from_secs(1);

impl Autopilot {
    /// An event of `/api/events`: a change by a user of a light that a
    /// program holds, a change of the library, or the state of a player.
    pub(super) fn heard(&self, text: &str) {
        let Ok(event) = serde_json::from_str::<Value>(text) else {
            return;
        };
        let field = |key: &str| event.get(key).and_then(Value::as_str);
        match field("kind") {
            Some("changed") if matches!(field("what"), Some("library" | "all")) => {
                for lane in self.lanes(&self.store.get()) {
                    lane.lock().lengths = None;
                }
            }
            Some("applied") if field("client") != Some(AUTOPILOT) => {
                let ids: Vec<DeviceId> = event
                    .get("ids")
                    .and_then(Value::as_array)
                    .map(Vec::as_slice)
                    .unwrap_or_default()
                    .iter()
                    .filter_map(Value::as_str)
                    .map(DeviceId::new)
                    .collect();
                for lane in self.lanes(&self.store.get()) {
                    let ours = lane.program_lights();
                    let lights: Vec<DeviceId> =
                        ids.iter().filter(|id| ours.contains(id)).cloned().collect();
                    if !lights.is_empty() {
                        let taking = Taking::of_event(&event, lights, self.now());
                        lane.touched(Touch::Lights(taking));
                    }
                }
            }
            Some("player") => {
                let device = field("device");
                let playing = running(&event);
                for lane in self.lanes(&self.store.get()) {
                    lane.player_heard(device, playing);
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
                    client: AUTOPILOT.into(),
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
                        // A lost `player` event leaves the record stale: read again.
                        Err(RecvError::Lagged(_)) => {
                            for lane in self.lanes(&self.store.get()) {
                                lane.lock().player = None;
                            }
                        }
                        Err(RecvError::Closed) => return,
                    }
                    continue;
                }
            }
            self.tick(&out).await;
        }
    }
}
