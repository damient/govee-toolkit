//! The state of the engine in memory, and the requests of the routes.

use std::collections::{BTreeSet, HashMap};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use axum::http::StatusCode;
use govee_toolkit::DeviceId;
use serde::Serialize;
use serde_json::json;
use tokio::sync::Notify;

use super::hands::{Hands, Takeover, Taking};
use super::model::{Active, Program, Scene};
use super::out::AUTOPILOT;
use super::plan::{self, Slot};
use super::{Clock, Random, Store};
use crate::events::Events;
use crate::player::{FULL, Holds};
use crate::signals::Awake;
use crate::store::Refusal;
use crate::{rooms, server, storage};

/// The end of a forced Stage scene whose length the engine has not read
/// yet. The next tick reads the lengths of the library.
pub(super) const LENGTH_UNKNOWN: i64 = i64::MAX;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum State {
    /// The schedules are switched off, and no program runs.
    Off,
    /// No program runs.
    Idle,
    Running,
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
    /// What users hold in the room, the oldest first.
    pub(crate) takeovers: Vec<Takeover>,
    /// The program holds the player.
    pub(crate) player: bool,
    /// The room level: the percent of each brightness of the program.
    pub(crate) level: u8,
}

/// Why a program stops.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Reason {
    /// `POST /api/autopilot/stop`.
    Stopped,
    /// The end of the schedule.
    End,
    /// The schedules were switched off under a program that a schedule
    /// started, or the program went away.
    Off,
}

/// A change by a user that the next tick handles.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Touch {
    /// An `applied` event on lights of the room.
    Lights(Taking),
    /// A request of the player: its `client` and its route.
    Player(Option<String>, String),
}

/// The room level, 1 to 100 percent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Level(pub(super) u8);

impl Default for Level {
    fn default() -> Self {
        Self(FULL)
    }
}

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
    pub(super) touched: Vec<Touch>,
    pub(super) hands: Hands,
    pub(super) level: Level,
    /// What the player got last: the holds and the level.
    pub(super) holds: Option<(Holds, u8)>,
    /// The lights that a release or the level gives back to the program:
    /// the next tick sends them the scene that shows.
    pub(super) dirty: BTreeSet<DeviceId>,
    /// A release took the player from a user: the next tick stops what the
    /// player plays before the program shows.
    pub(super) reclaim: bool,
    pub(super) lengths: Option<HashMap<Scene, u32>>,
    pub(super) status: Option<Status>,
    /// The engine started the player since the last stop: a Stage scene, or
    /// the track of a basic scene. A basic scene with no track leaves that
    /// track playing, so a later scene does not clear it.
    pub(super) music: bool,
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
            takeovers: Vec::new(),
            player: true,
            level: FULL,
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
            music: run.music,
            holds: run.holds.take(),
            ..Run::default()
        };
        Ok(())
    }

    /// Stops the program that runs, from the page.
    pub(crate) async fn stop(&self) -> Result<(), Refusal> {
        if self.store.get().active.is_some() {
            self.write(None, self.now()).await?;
            self.announce(Reason::Stopped);
        }
        self.wake.notify_one();
        Ok(())
    }

    /// Publishes why the program stopped, and the idle status.
    pub(super) fn announce(&self, reason: Reason) {
        let mut run = self.lock();
        run.forced = None;
        run.touched.clear();
        run.hands.clear();
        run.level = Level::default();
        run.dirty.clear();
        // A read before the next tick answers the stop, not the program.
        let status = self.idle_status();
        run.status = Some(status.clone());
        drop(run);
        self.awake.set(false);
        self.events.publish(
            "autopilot",
            json!({ "status": status, "stopped": reason }),
            None,
        );
    }

    /// Shows `scene` from now on the room of the program that runs, and keeps
    /// the program. `None` is the base scene. A scene that the program does
    /// not play takes `duration_s`. A Stage scene with no `duration_s` plays
    /// for its own length.
    ///
    /// # Errors
    ///
    /// 409 with no program that runs. 400 for a basic scene out of the
    /// program with no `duration_s`, or a `duration_s` out of 1 to 86400.
    pub(crate) fn force(
        &self,
        scene: Option<Scene>,
        duration_s: Option<u32>,
    ) -> Result<(), Refusal> {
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
                let bad = |text: &str| Refusal(StatusCode::BAD_REQUEST, text.to_owned());
                if duration_s.is_some_and(|seconds| !(1..=86_400).contains(&seconds)) {
                    return Err(bad("`duration_s` is out of 1 to 86400"));
                }
                let planned = program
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
                    .flatten();
                match (duration_s.or(planned), scene) {
                    (Some(seconds), _) => now + i64::from(seconds),
                    (None, Scene::Stage { .. }) => {
                        length(scene).map_or(LENGTH_UNKNOWN, |seconds| now + i64::from(seconds))
                    }
                    (None, Scene::Basic { .. }) => {
                        return Err(bad("a basic scene out of the program needs `duration_s`"));
                    }
                }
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

    /// A change by a user, from the `client` of its request. The changes
    /// of the engine are not one.
    pub(super) fn touched(&self, client: Option<&str>, touch: Touch) {
        if client == Some(AUTOPILOT) || self.store.get().active.is_none() {
            return;
        }
        self.lock().touched.push(touch);
        self.wake.notify_one();
    }

    /// A request of the player by a user. `path` is its route.
    pub(crate) fn touched_player(&self, client: Option<&str>, path: &str) {
        let touch = Touch::Player(client.map(str::to_owned), path.to_owned());
        self.touched(client, touch);
    }
}
