//! The state of the engine in memory, and the requests of the routes.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use axum::http::StatusCode;
use serde::Serialize;
use serde_json::json;
use tokio::sync::Notify;

use super::model::{Active, Program, Scene};
use super::out::AUTOPILOT;
use super::plan::{self, Slot};
use super::{Clock, Random, Store};
use crate::events::Events;
use crate::signals::Awake;
use crate::store::Refusal;
use crate::{rooms, server, storage};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum State {
    /// The schedules are switched off, and no program runs.
    Off,
    /// No program runs.
    Idle,
    Running,
    /// A remote action holds the room.
    Suspended,
}

/// The record of `GET /api/autopilot` and of the `autopilot` event.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct Status {
    pub(crate) state: State,
    pub(crate) program: Option<String>,
    /// What shows now: `None` is the base scene.
    pub(crate) scene: Option<Scene>,
    /// The end of what shows now, in seconds since 1970.
    pub(crate) ends: Option<i64>,
    /// A scene that the page forced.
    pub(crate) forced: bool,
    /// The lights that did not take the last change. The engine sends it
    /// again.
    pub(crate) waiting: Vec<String>,
}

/// Why a program stops.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Reason {
    /// A user changed a light of the room, or the player.
    Manual,
    /// `POST /api/autopilot/stop`.
    Stopped,
    /// The end of the schedule.
    End,
    /// The schedules were switched off under a program that a schedule
    /// started, or the program went away.
    Off,
}

/// A change by a user: the `client` of its request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Touch(pub(super) Option<String>);

/// What the engine sent last.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Shown {
    pub(super) program: String,
    /// The basic scene of the base, at the time of the send.
    pub(super) base: String,
    pub(super) slot: Slot,
}

#[derive(Debug, Default)]
pub(super) struct Run {
    pub(super) shown: Option<Shown>,
    pub(super) waiting: Vec<String>,
    /// The time of the next send to the lights in `waiting`.
    pub(super) retry: i64,
    pub(super) forced: Option<Slot>,
    /// The time of the last remote change, while a remote action holds
    /// the room.
    pub(super) held: Option<i64>,
    /// A change by a user that the next tick handles.
    pub(super) touched: Option<Touch>,
    pub(super) lengths: Option<HashMap<Scene, u32>>,
    pub(super) status: Option<Status>,
    /// A stop that leaves the player as it is: a user took the room.
    pub(super) keep: bool,
}

#[derive(Debug)]
pub(crate) struct Autopilot {
    pub(super) store: Arc<Store>,
    pub(super) server: Arc<server::Store>,
    pub(super) rooms: Arc<rooms::Store>,
    pub(super) events: Events,
    pub(super) clock: Arc<dyn Clock>,
    pub(super) random: Arc<dyn Random>,
    pub(super) awake: Awake,
    pub(super) run: Mutex<Run>,
    pub(super) wake: Notify,
}

impl Autopilot {
    pub(crate) fn new(
        store: Arc<Store>,
        server: Arc<server::Store>,
        rooms: Arc<rooms::Store>,
        events: Events,
        clock: Arc<dyn Clock>,
        random: Arc<dyn Random>,
        awake: Awake,
    ) -> Self {
        Self {
            store,
            server,
            rooms,
            events,
            clock,
            random,
            awake,
            run: Mutex::new(Run::default()),
            wake: Notify::new(),
        }
    }

    pub(crate) fn store(&self) -> Arc<Store> {
        Arc::clone(&self.store)
    }

    pub(super) fn lock(&self) -> MutexGuard<'_, Run> {
        self.run.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(super) fn now(&self) -> i64 {
        self.clock.now().timestamp().as_second()
    }

    pub(crate) fn enabled(&self) -> bool {
        self.server.get().settings.autopilot
    }

    pub(crate) fn status(&self) -> Status {
        self.lock()
            .status
            .clone()
            .unwrap_or_else(|| self.idle_status())
    }

    pub(super) fn idle_status(&self) -> Status {
        Status {
            state: if self.enabled() {
                State::Idle
            } else {
                State::Off
            },
            program: None,
            scene: None,
            ends: None,
            forced: false,
            waiting: Vec::new(),
        }
    }

    pub(super) fn room(&self, program: &Program) -> Vec<String> {
        self.rooms
            .get()
            .devices(&program.room)
            .unwrap_or_default()
            .iter()
            .map(ToString::to_string)
            .collect()
    }

    /// Writes the program that runs, and publishes the change.
    pub(super) async fn write(&self, active: Option<Active>, since: i64) -> std::io::Result<()> {
        let store = Arc::clone(&self.store);
        let changed = storage::blocking(move || {
            store.changed(|file| {
                file.active = active;
                file.since = since;
            })
        })
        .await?;
        if changed.is_some() {
            self.events
                .publish("changed", json!({ "what": "autopilot" }), None);
        }
        Ok(())
    }

    /// Starts `program` now, by hand. The switch does not apply.
    pub(crate) async fn start(&self, program: &str) -> Result<(), Refusal> {
        if self.store.get().program(program).is_none() {
            return Err(Refusal(
                StatusCode::NOT_FOUND,
                format!("there is no Autopilot program `{program}`"),
            ));
        }
        self.begin(program, self.now(), None, true).await?;
        self.wake.notify_one();
        Ok(())
    }

    pub(super) async fn begin(
        &self,
        program: &str,
        at: i64,
        until: Option<i64>,
        manual: bool,
    ) -> std::io::Result<()> {
        let active = Active {
            program: program.to_owned(),
            started: at,
            until,
            seed: self.random.seed(),
            manual,
        };
        self.write(Some(active), at).await?;
        let mut run = self.lock();
        let lengths = run.lengths.take();
        *run = Run {
            shown: run.shown.take(),
            lengths,
            status: run.status.take(),
            ..Run::default()
        };
        Ok(())
    }

    /// Stops the program that runs, from the page.
    pub(crate) async fn stop(&self) -> Result<(), Refusal> {
        if self.store.get().active.is_some() {
            self.write(None, self.now()).await?;
            self.announce(Reason::Stopped, None);
        }
        self.wake.notify_one();
        Ok(())
    }

    /// Publishes why the program stopped. `by` is the `client` of the change.
    pub(super) fn announce(&self, reason: Reason, by: Option<&str>) {
        let mut run = self.lock();
        run.forced = None;
        run.held = None;
        run.touched = None;
        run.keep = reason == Reason::Manual;
        drop(run);
        self.events.publish(
            "autopilot",
            json!({ "status": self.idle_status(), "stopped": reason, "by": by }),
            None,
        );
    }

    /// Shows `scene` of the program that runs, from now, and keeps the
    /// program. `None` is the base scene.
    pub(crate) fn force(&self, scene: Option<Scene>) -> Result<(), Refusal> {
        let file = self.store.get();
        let refused = |text: &str| Refusal(StatusCode::CONFLICT, text.to_owned());
        let active = file
            .active
            .as_ref()
            .ok_or_else(|| refused("no program runs"))?;
        let program = file
            .program(&active.program)
            .ok_or_else(|| refused("no program runs"))?;
        let now = self.now();
        let lengths = self.lock().lengths.clone().unwrap_or_default();
        let length = |scene: &Scene| lengths.get(scene).copied();
        let slot = plan::at(program, &length, active.seed, now - active.started);
        let until = match &scene {
            None => slot.until + active.started,
            Some(scene) => {
                let duration = program
                    .random
                    .iter()
                    .filter(|random| random.scene == *scene)
                    .map(|random| random.duration_s)
                    .chain(
                        program
                            .timed
                            .iter()
                            .filter(|t| t.scene == *scene)
                            .map(|t| t.duration_s),
                    )
                    .next()
                    .ok_or_else(|| {
                        Refusal(
                            StatusCode::BAD_REQUEST,
                            "the program does not play this scene".to_owned(),
                        )
                    })?;
                let seconds = duration
                    .or_else(|| length(scene))
                    .ok_or_else(|| refused("the Stage scene has no length"))?;
                now + i64::from(seconds)
            }
        };
        self.lock().forced = Some(Slot {
            scene,
            from: now,
            until,
        });
        self.wake.notify_one();
        Ok(())
    }

    /// A user changed the room. `client` is the `X-Studio-Client` of the
    /// request: a remote action holds the program, any other stops it.
    pub(crate) fn touched(&self, client: Option<&str>) {
        if client == Some(AUTOPILOT) || self.store.get().active.is_none() {
            return;
        }
        self.lock().touched = Some(Touch(client.map(str::to_owned)));
        self.wake.notify_one();
    }
}
