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

/// The end of a forced Stage scene whose length the engine has not read
/// yet. The next tick reads the lengths of the library.
pub(super) const LENGTH_UNKNOWN: i64 = i64::MAX;

/// What one program shows in its room.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct Running {
    pub(crate) room: String,
    pub(crate) program: String,
    /// What shows now: `None` is the base scene. The base scene shows in
    /// place of a Stage scene while another program holds the player.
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
    /// The program holds the player of its room.
    pub(crate) player: bool,
    /// The program started later on the same audio output, which holds the
    /// player in place of this program.
    pub(crate) player_holder: Option<String>,
    /// The lights of the room that a program started later holds.
    pub(crate) lent: Vec<String>,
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
    pub(super) status: Option<Running>,
    /// The engine started the player since the last stop: a Stage scene, or
    /// the track of a basic scene. A basic scene with no track leaves that
    /// track playing, so a later scene does not clear it.
    pub(super) music: bool,
    /// The lights of the room that a program started later holds. The
    /// program sends them nothing, and its show leaves them.
    pub(super) lent: BTreeSet<DeviceId>,
    pub(super) share: Share,
    /// The audio output of the player of the room, and whether that player
    /// plays. The `player` events keep it. `None`: the next check reads it.
    pub(super) player: Option<(Option<String>, bool)>,
}

/// The player of an audio output that rooms share.
#[derive(Debug, Default, Clone)]
pub(super) struct Share {
    /// A program started later in a room with the same audio output holds
    /// the player. The program shows its base in place of a Stage scene.
    pub(super) yielded: bool,
    /// The program that holds the player when `yielded`.
    pub(super) holder: Option<String>,
    /// What shows needs the player: a Stage scene, or a basic scene with a
    /// track. A change of the player shows it again.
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

    /// The program that runs in the room.
    pub(super) fn active(&self) -> Option<Active> {
        self.store.get().active_in(&self.room).cloned()
    }

    /// The lights of the room that the program holds: a program started
    /// later holds the lights that it shares with this room.
    pub(super) fn room(&self) -> Vec<String> {
        let devices = self.rooms.get().devices(&self.room).unwrap_or_default();
        let run = self.lock();
        devices
            .iter()
            .filter(|id| !run.lent.contains(*id))
            .map(ToString::to_string)
            .collect()
    }

    /// The program holds the player: no user holds it, and no program
    /// started later on the same audio output.
    pub(super) fn has_player(&self) -> bool {
        let run = self.lock();
        run.hands.player().is_none() && !run.share.yielded
    }

    /// Writes the program that runs in the room, and publishes the change.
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

    /// Forgets what users hold, the forced scene and the level of the
    /// program that stopped.
    pub(super) fn stopped(&self) {
        let mut run = self.lock();
        run.forced = None;
        run.touched.clear();
        run.hands.clear();
        run.level = Level::default();
        run.dirty.clear();
        run.status = None;
    }

    /// The lights that a program started later holds, and the program
    /// started later that holds the player. A light that comes back gets the
    /// scene that shows. A change of the player shows the scene again.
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
            // The other program sends its own holds, and its show is not
            // this program's to stop.
            run.holds = None;
            if yielded {
                run.music = false;
            }
        }
    }

    /// Shows `scene` from now on the room, and keeps the program. `None`
    /// is the base scene. A scene that the program does not play takes
    /// `duration_s`. A Stage scene with no `duration_s` plays for its own
    /// length.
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

    /// A change by a user. The changes of the engine are not one.
    pub(super) fn touched(&self, touch: Touch) {
        if self.active().is_none() {
            return;
        }
        self.lock().touched.push(touch);
        self.wake.notify_one();
    }
}
