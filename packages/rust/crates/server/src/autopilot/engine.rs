//! The programs of all rooms: one program per room, the requests of the
//! routes, and who holds a light or a player that two rooms share.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex, MutexGuard};

use axum::http::StatusCode;
use govee_toolkit::DeviceId;
use serde::Serialize;
use serde_json::json;
use tokio::sync::Notify;

use super::lane::{Lane, Reason, Running, Touch};
use super::model::{Active, Autopilot as File, Scene};
use super::out::AUTOPILOT;
use super::{Clock, Random, Store};
use crate::events::Events;
use crate::signals::Awake;
use crate::store::Refusal;
use crate::sync::lock;
use crate::{rooms, server};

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
    /// One per program that runs, the oldest start first.
    pub(crate) running: Vec<Running>,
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
    /// By room.
    pub(super) lanes: Mutex<BTreeMap<String, Arc<Lane>>>,
    pub(super) wake: Arc<Notify>,
    /// The last status that the engine published.
    pub(super) status: Mutex<Option<Status>>,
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
            lanes: Mutex::new(BTreeMap::new()),
            wake: Arc::new(Notify::new()),
            status: Mutex::new(None),
        }
    }

    pub(crate) fn store(&self) -> Arc<Store> {
        Arc::clone(&self.store)
    }

    pub(crate) fn enabled(&self) -> bool {
        self.server.get().settings.autopilot
    }

    pub(super) fn now(&self) -> i64 {
        self.clock.now().timestamp().as_second()
    }

    fn table(&self) -> MutexGuard<'_, BTreeMap<String, Arc<Lane>>> {
        lock(&self.lanes)
    }

    /// The lane of `room`. The first call makes it.
    pub(super) fn lane(&self, room: &str) -> Arc<Lane> {
        let mut lanes = self.table();
        let lane = lanes.entry(room.to_owned()).or_insert_with(|| {
            Arc::new(Lane {
                room: room.to_owned(),
                store: Arc::clone(&self.store),
                rooms: Arc::clone(&self.rooms),
                events: self.events.clone(),
                clock: Arc::clone(&self.clock),
                random: Arc::clone(&self.random),
                run: Mutex::default(),
                wake: Arc::clone(&self.wake),
            })
        });
        Arc::clone(lane)
    }

    /// The lanes of the rooms whose program stopped first, then the lanes
    /// of the programs that run, the oldest start first. A program that
    /// stops gives the player back before an older one takes it.
    pub(super) fn lanes(&self, file: &File) -> Vec<Arc<Lane>> {
        let mut lanes: Vec<Arc<Lane>> = self.table().values().cloned().collect();
        let started = |lane: &Arc<Lane>| {
            file.active_in(&lane.room)
                .map(|a| (a.started, a.program.clone()))
        };
        lanes.sort_by_cached_key(|lane| {
            let started = started(lane);
            (started.is_some(), started)
        });
        lanes
    }

    pub(crate) fn status(&self) -> Status {
        let file = self.store.get();
        let mut running: Vec<Running> = self
            .lanes(&file)
            .iter()
            .filter_map(|lane| lane.lock().status.clone())
            .collect();
        running.retain(|r| file.active_in(&r.room).map(|a| &a.program) == Some(&r.program));
        let state = match (running.is_empty(), self.enabled()) {
            (false, _) => State::Running,
            (true, true) => State::Idle,
            (true, false) => State::Off,
        };
        Status { state, running }
    }

    /// Starts `program` now, by hand, in its room. The program that runs in
    /// that room stops. The switch does not apply.
    pub(crate) async fn start(&self, program: &str) -> Result<(), Refusal> {
        let room = self
            .store
            .get()
            .program(program)
            .map(|p| p.room.clone())
            .ok_or_else(|| {
                Refusal(
                    StatusCode::NOT_FOUND,
                    format!("there is no Autopilot program `{program}`"),
                )
            })?;
        self.lane(&room)
            .begin(program, self.now(), None, true)
            .await?;
        self.wake.notify_one();
        Ok(())
    }

    /// Stops `program`, or every program with `None`.
    pub(crate) async fn stop(&self, program: Option<&str>) -> Result<(), Refusal> {
        let file = self.store.get();
        let stopping: Vec<Active> = file
            .active
            .iter()
            .filter(|a| program.is_none_or(|id| a.program == id))
            .cloned()
            .collect();
        if program.is_some() && stopping.is_empty() {
            return Err(Refusal(
                StatusCode::CONFLICT,
                "that program does not run".to_owned(),
            ));
        }
        for active in stopping {
            let Some(room) = file.room_of(&active) else {
                continue;
            };
            let lane = self.lane(room);
            lane.write(None, self.now()).await?;
            self.announce(&lane, &active.program, Reason::Stopped);
        }
        self.wake.notify_one();
        Ok(())
    }

    /// Publishes why the program of `lane` stopped, and the status.
    pub(super) fn announce(&self, lane: &Lane, program: &str, reason: Reason) {
        lane.stopped();
        let status = self.status();
        *self.lock_status() = Some(status.clone());
        self.awake.set(status.state == State::Running);
        self.events.publish(
            "autopilot",
            json!({ "status": status, "stopped": reason, "program": program }),
            None,
        );
    }

    fn lock_status(&self) -> MutexGuard<'_, Option<Status>> {
        lock(&self.status)
    }

    /// Publishes the status when it changed, and keeps the system awake
    /// while a program runs.
    pub(super) fn publish(&self) {
        let status = self.status();
        let mut last = self.lock_status();
        if last.as_ref() == Some(&status) {
            return;
        }
        *last = Some(status.clone());
        drop(last);
        self.awake.set(status.state == State::Running);
        self.events
            .publish("autopilot", json!({ "status": status }), None);
    }

    /// The lane of the program that a request names. With no program, the
    /// one program that runs.
    ///
    /// # Errors
    ///
    /// 409 when no program runs, when `program` does not run, or with no
    /// `program` while two programs run.
    pub(super) fn named(&self, program: Option<&str>) -> Result<Arc<Lane>, Refusal> {
        let file = self.store.get();
        let refused = |text: &str| Refusal(StatusCode::CONFLICT, text.to_owned());
        let active = match program {
            Some(id) => file.active.iter().find(|a| a.program == id),
            None if file.active.len() > 1 => {
                return Err(refused("two programs run: name the program"));
            }
            None => file.active.first(),
        };
        let room = active
            .and_then(|a| file.room_of(a))
            .ok_or_else(|| refused("no program runs"))?;
        Ok(self.lane(room))
    }

    /// [`Lane::force`] on the program that `program` names.
    ///
    /// # Errors
    ///
    /// As [`Self::named`] and [`Lane::force`].
    pub(crate) fn force(
        &self,
        program: Option<&str>,
        scene: Option<Scene>,
        duration_s: Option<u32>,
    ) -> Result<(), Refusal> {
        self.named(program)?.force(scene, duration_s)
    }

    /// The audio output of `room`. `None` is the default output.
    pub(super) fn device_of(&self, room: &str) -> Option<String> {
        self.rooms.get().audio(room)
    }

    /// Works out, for each program that runs, the lights that a program
    /// started later holds, and the program that holds its player: the
    /// latest start on the same audio output.
    pub(super) fn arbitrate_rooms(&self, file: &File) {
        let rooms = self.rooms.get();
        let devices = |room: &str| -> BTreeSet<DeviceId> {
            rooms
                .devices(room)
                .unwrap_or_default()
                .into_iter()
                .collect()
        };
        let running: Vec<(&Active, &str)> = file
            .active
            .iter()
            .filter_map(|a| Some((a, file.room_of(a)?)))
            .collect();
        let later = |a: &Active, b: &Active| (b.started, &b.program) > (a.started, &a.program);
        for lane in self.lanes(file) {
            let Some(mine) = file.active_in(&lane.room) else {
                lane.assign(BTreeSet::new(), None);
                continue;
            };
            let own = devices(&lane.room);
            let device = rooms.audio(&lane.room);
            let mut lent = BTreeSet::new();
            let mut holder: Option<&Active> = None;
            for (other, room) in &running {
                if *room == lane.room || !later(mine, other) {
                    continue;
                }
                lent.extend(devices(room).intersection(&own).cloned());
                if rooms.audio(room) == device && holder.is_none_or(|h| later(h, other)) {
                    holder = Some(other);
                }
            }
            lane.assign(lent, holder.map(|h| h.program.clone()));
        }
    }

    /// A request of the player by a user, on the player of the output
    /// `device`. The program that holds that player takes the touch.
    pub(crate) fn touched_player(&self, client: Option<&str>, path: &str, device: Option<&str>) {
        if client == Some(AUTOPILOT) {
            return;
        }
        let file = self.store.get();
        for lane in self.lanes(&file) {
            if file.active_in(&lane.room).is_none()
                || self.device_of(&lane.room).as_deref() != device
                || lane.lock().share.yielded
            {
                continue;
            }
            lane.touched(Touch::Player(client.map(str::to_owned), path.to_owned()));
        }
    }
}

#[cfg(test)]
impl Autopilot {
    /// The status of the first program that runs, or an empty one.
    pub(super) fn running(&self) -> Running {
        self.status().running.into_iter().next().unwrap_or(Running {
            room: String::new(),
            program: String::new(),
            scene: None,
            ends: None,
            forced: false,
            waiting: Vec::new(),
            takeovers: Vec::new(),
            player: true,
            player_holder: None,
            lent: Vec::new(),
            level: crate::player::FULL,
        })
    }
}
