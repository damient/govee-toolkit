//! The program of one room: its state in memory, and its start and stop.

use std::collections::{BTreeSet, HashMap};
use std::sync::{Arc, Mutex, MutexGuard};

use axum::http::StatusCode;
use govee_toolkit::DeviceId;
use serde::Serialize;
use serde_json::json;
use tokio::sync::Notify;

use super::hands::{Hands, Takeover, Taking};
use super::model::{Active, Program, Scene};
use super::plan::{self, Slot};
use super::{Clock, Random, Store};
use crate::events::Events;
use crate::player::{FULL, Holds};
use crate::store::Refusal;
use crate::sync::lock;
use crate::{rooms, storage};

/// The end of a forced Stage scene whose length the next tick reads.
pub(super) const LENGTH_UNKNOWN: i64 = i64::MAX;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct Running {
    pub(crate) room: String,
    pub(crate) program: String,
    /// `None` is the base scene.
    pub(crate) scene: Option<Scene>,
    /// The end of what shows now, in seconds since 1970.
    pub(crate) ends: Option<i64>,
    pub(crate) forced: bool,
    /// The lights that did not take the last change.
    pub(crate) waiting: Vec<String>,
    pub(crate) takeovers: Vec<Takeover>,
    pub(crate) player: bool,
    pub(crate) player_holder: Option<String>,
    /// The lights of the room that a program started later holds.
    pub(crate) lent: Vec<String>,
    pub(crate) level: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Reason {
    /// `POST /api/autopilot/stop`.
    Stopped,
    End,
    /// The schedules went off, or the program went away.
    Off,
}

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
    /// The lights that a release or the level gives back to the program.
    pub(super) dirty: BTreeSet<DeviceId>,
    /// A release took the player from a user: the next tick stops it first.
    pub(super) reclaim: bool,
    pub(super) lengths: Option<HashMap<Scene, u32>>,
    pub(super) status: Option<Running>,
    /// The engine started the player since the last stop. A basic scene with
    /// no track leaves the track playing, so do not clear it there.
    pub(super) music: bool,
    /// The program sends these lights nothing, and its show leaves them.
    pub(super) lent: BTreeSet<DeviceId>,
    pub(super) share: Share,
    /// The audio output of the player, and whether it plays. The `player`
    /// events keep it. `None`: the next check reads it.
    pub(super) player: Option<(Option<String>, bool)>,
}

#[derive(Debug, Default, Clone)]
pub(super) struct Share {
    /// A program started later on the same audio output holds the player.
    /// This program shows its base in place of a Stage scene.
    pub(super) yielded: bool,
    pub(super) holder: Option<String>,
    /// What shows needs the player: a Stage scene, or a track.
    pub(super) wanted: bool,
}

#[derive(Debug)]
pub(crate) struct Lane {
    pub(super) room: String,
    pub(super) store: Arc<Store>,
    pub(super) rooms: Arc<rooms::Store>,
    pub(super) events: Events,
    pub(super) clock: Arc<dyn Clock>,
    pub(super) random: Arc<dyn Random>,
    pub(super) run: Mutex<Run>,
    pub(super) wake: Arc<Notify>,
}

impl Lane {
    pub(super) fn lock(&self) -> MutexGuard<'_, Run> {
        lock(&self.run)
    }

    pub(super) fn now(&self) -> i64 {
        self.clock.now().timestamp().as_second()
    }

    /// The slot of the timeline at `second`, in seconds since 1970.
    pub(super) fn slot_at(&self, program: &Program, active: &Active, second: i64) -> Slot {
        let lengths = self.lock().lengths.clone().unwrap_or_default();
        let length = |scene: &Scene| lengths.get(scene).copied();
        let slot = plan::at(program, &length, active.seed, second - active.started);
        Slot {
            scene: slot.scene,
            from: slot.from + active.started,
            until: slot.until + active.started,
        }
    }

    pub(super) fn active(&self) -> Option<Active> {
        self.store.get().active_in(&self.room).cloned()
    }

    pub(super) fn room(&self) -> Vec<String> {
        let devices = self.rooms.get().devices(&self.room).unwrap_or_default();
        let run = self.lock();
        devices
            .iter()
            .filter(|id| !run.lent.contains(*id))
            .map(ToString::to_string)
            .collect()
    }

    pub(super) fn has_player(&self) -> bool {
        let run = self.lock();
        run.hands.player().is_none() && !run.share.yielded
    }

    pub(super) async fn write(&self, active: Option<Active>, since: i64) -> std::io::Result<()> {
        let store = Arc::clone(&self.store);
        let room = self.room.clone();
        let changed = storage::blocking(move || {
            store.changed(|file| {
                let others: Vec<Active> = file
                    .active
                    .iter()
                    .filter(|a| file.room_of(a) != Some(room.as_str()))
                    .cloned()
                    .collect();
                file.active = others;
                file.active.extend(active);
                file.stops.insert(room, since);
            })
        })
        .await?;
        if changed.is_some() {
            self.events
                .publish("changed", json!({ "what": "autopilot" }), None);
        }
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
            lent: std::mem::take(&mut run.lent),
            share: std::mem::take(&mut run.share),
            ..Run::default()
        };
        Ok(())
    }

    pub(super) fn stopped(&self) {
        let mut run = self.lock();
        run.forced = None;
        run.touched.clear();
        run.hands.clear();
        run.level = Level::default();
        run.dirty.clear();
        run.status = None;
    }

    /// Takes the lights and the player that programs started later hold.
    pub(super) fn assign(&self, lent: BTreeSet<DeviceId>, holder: Option<String>) {
        let yielded = holder.is_some();
        let mut run = self.lock();
        run.share.holder = holder;
        let back: Vec<DeviceId> = run.lent.difference(&lent).cloned().collect();
        run.dirty.extend(back);
        run.lent = lent;
        if run.share.yielded != yielded {
            run.share.yielded = yielded;
            if run.share.wanted {
                run.shown = None;
            }
            // The other program sends its own holds and owns its show.
            run.holds = None;
            if yielded {
                run.music = false;
            }
        }
    }

    /// `None` is the base scene. A Stage scene with no `duration_s` plays for
    /// its own length. 409 with no program, 400 for a bad `duration_s`.
    pub(crate) fn force(
        &self,
        scene: Option<Scene>,
        duration_s: Option<u32>,
    ) -> Result<(), Refusal> {
        let file = self.store.get();
        let refused = |text: &str| Refusal(StatusCode::CONFLICT, text.to_owned());
        let active = file
            .active_in(&self.room)
            .ok_or_else(|| refused("no program runs"))?;
        let program = file
            .program(&active.program)
            .ok_or_else(|| refused("no program runs"))?;
        let now = self.now();
        let until = match &scene {
            None => self.slot_at(program, active, now).until,
            Some(scene) => {
                let bad = |text: &str| Refusal(StatusCode::BAD_REQUEST, text.to_owned());
                if duration_s.is_some_and(|seconds| !(1..=86_400).contains(&seconds)) {
                    return Err(bad("`duration_s` is out of 1 to 86400"));
                }
                let planned = program
                    .scenes()
                    .find(|(planned, _)| *planned == scene)
                    .and_then(|(_, duration_s)| duration_s);
                match (duration_s.or(planned), scene) {
                    (Some(seconds), _) => now + i64::from(seconds),
                    (None, Scene::Stage { .. }) => {
                        let length = self
                            .lock()
                            .lengths
                            .as_ref()
                            .and_then(|l| l.get(scene).copied());
                        length.map_or(LENGTH_UNKNOWN, |seconds| now + i64::from(seconds))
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

    /// A change by a user. Do not call it for a change of the engine.
    pub(super) fn touched(&self, touch: Touch) {
        if self.active().is_none() {
            return;
        }
        self.lock().touched.push(touch);
        self.wake.notify_one();
    }
}
