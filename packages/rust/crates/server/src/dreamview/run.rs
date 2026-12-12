//! The start and the stop of `DreamView`.

use std::sync::Arc;
use std::time::Duration;

use futures_util::future::join_all;
use tokio::sync::oneshot;
use tokio::task::JoinHandle;

use super::engine::{Engine, FRAME_HZ, Out, start_feed};
use super::rig::{LightState, Sink};
use super::screen::{Mapper, Target};
use super::settings::Mode;
use super::{DreamView, Fault, State, Status};
use crate::storage;

/// The time for the lights of a stopped scene to take back their state
/// before `DreamView` reads it.
const SETTLE: Duration = Duration::from_millis(600);

#[derive(Debug)]
pub(crate) struct Running {
    stop: oneshot::Sender<()>,
    task: JoinHandle<Vec<Box<dyn Sink>>>,
}

async fn close(sinks: Vec<Box<dyn Sink>>) {
    join_all(sinks.into_iter().map(Sink::close)).await;
}

async fn finish(running: Running) {
    let _ = running.stop.send(());
    close(running.task.await.unwrap_or_default()).await;
}

impl DreamView {
    /// Stops the Stage player and Autopilot, then opens each light. A start
    /// while `DreamView` is on stops it first.
    pub(crate) async fn start(&self, mode: Mode) -> Status {
        let mut run = self.run.lock().await;
        if let Some(running) = run.take() {
            finish(running).await;
        }
        self.take_lights().await;
        self.shared.own(true);
        self.shared.update(|status| {
            *status = Status {
                state: State::Starting,
                mode,
                lights: Vec::new(),
                fault: None,
            };
        });
        let store = Arc::clone(&self.settings);
        let saved = storage::blocking(move || store.update(|settings| settings.mode = mode)).await;
        let opened = match saved {
            Ok(_) => self.open(mode).await,
            Err(error) => Err(Fault::new("settings", error.to_string())),
        };
        match opened {
            Ok(running) => *run = Some(running),
            Err(fault) => {
                self.shared.own(false);
                self.shared.update(|status| {
                    status.state = State::Failed;
                    status.fault = Some(fault);
                });
            }
        }
        drop(run);
        self.shared.status()
    }

    /// Closes the streams and puts each light back as it was at the start.
    pub(crate) async fn stop(&self) -> Status {
        let mut run = self.run.lock().await;
        if let Some(running) = run.take() {
            finish(running).await;
        }
        self.shared.own(false);
        self.shared.update(|status| {
            status.state = State::Off;
            status.lights.clear();
            status.fault = None;
        });
        drop(run);
        self.status().await
    }

    /// Ends what else sends to the lights. Autopilot first: its stop can
    /// start the player again.
    async fn take_lights(&self) {
        let _ = self.autopilot.stop(None).await;
        let mut busy = false;
        for player in self.players.all() {
            let state = player.state();
            let status = state.get("state").and_then(serde_json::Value::as_str);
            if matches!(status, Some("playing" | "paused")) {
                busy = true;
                let _ = player.stop(None);
            }
        }
        if busy {
            tokio::time::sleep(SETTLE).await;
        }
    }

    async fn open(&self, mode: Mode) -> Result<Running, Fault> {
        let settings = self.settings.get();
        let feed = start_feed(&self.sources, mode, &settings, FRAME_HZ).await?;
        let mut lights = self
            .rig
            .lights(&settings.lights)
            .await
            .map_err(|error| Fault::new("lights", error))?;
        self.context.keep_room(&settings, &mut lights)?;
        let hz = f64::from(FRAME_HZ);
        let opening = lights.iter().map(|light| async move {
            if light.state == LightState::Ok {
                Some(self.rig.open(light, hz).await)
            } else {
                None
            }
        });
        let opened = join_all(opening).await;
        let mut outs = Vec::new();
        let mut sinks = Vec::new();
        for (light, opened) in lights.iter_mut().zip(opened) {
            match opened {
                Some(Ok(sink)) => {
                    light.rate_hz = Some(sink.rate_hz());
                    light.zones = Some(sink.zones());
                    sinks.push((light.clone(), sink));
                }
                Some(Err(error)) => {
                    tracing::warn!(device = %light.device, %error, "DreamView cannot open the light");
                    light.state = LightState::Unreachable;
                    light.error = Some(error);
                }
                None => {}
            }
        }
        self.shared
            .update(|status| status.lights.clone_from(&lights));
        if sinks.is_empty() {
            let message = if lights.is_empty() {
                "no light takes colors over lan"
            } else {
                "no light answered"
            };
            return Err(Fault::new("no_lights", message));
        }
        let targets: Vec<Target> = sinks
            .iter()
            .map(|(light, sink)| Target {
                device: light.device.clone(),
                zones: sink.zones(),
            })
            .collect();
        let maps = match mode {
            Mode::Screen => self.context.mapper(&settings, &targets).map(|m| (m, None)),
            Mode::Music => {
                let spread = self.context.spread(&settings, &targets);
                spread.map(|spread| (Mapper::default(), spread))
            }
        };
        let (mapper, spread) = match maps {
            Ok(mapped) => mapped,
            Err(fault) => {
                close(sinks.into_iter().map(|(_, sink)| sink).collect()).await;
                return Err(fault);
            }
        };
        for (index, (light, sink)) in sinks.into_iter().enumerate() {
            outs.push(Out::new(light, sink, index as u64));
        }
        let engine = Engine::new(super::engine::Parts {
            feed,
            outs,
            mapper,
            spread,
            settings,
            store: Arc::clone(&self.settings),
            context: Arc::clone(&self.context),
            sources: Arc::clone(&self.sources),
            rig: Arc::clone(&self.rig),
            shared: Arc::clone(&self.shared),
        });
        // Before the spawn: a fault of the engine sets `failed` after it.
        self.shared.update(|status| status.state = State::On);
        let (stop, stopped) = oneshot::channel();
        let task = tokio::spawn(engine.run(stopped));
        Ok(Running { stop, task })
    }
}
