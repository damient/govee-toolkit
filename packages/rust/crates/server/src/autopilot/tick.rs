//! One tick of the engine: what users hold, which program runs, and what
//! the room must show now. The engine sends only what changed, and sends
//! again to the lights that did not take the last change.

use std::collections::BTreeSet;

use govee_toolkit::DeviceId;

use super::engine::{Autopilot, LENGTH_UNKNOWN, Reason, Shown, State};
use super::model::{Active, Program, Scene};
use super::out::{Out, room_changes};
use super::plan::{self, Slot};
use super::schedule;

/// The time from a send to a light that did not take it to the next send.
const RETRY_S: i64 = 10;

impl Autopilot {
    pub(crate) async fn tick(&self, out: &impl Out) {
        let now = self.clock.now();
        let second = now.timestamp().as_second();
        self.arbitrate(out, second).await;
        let file = self.store.get();
        if self.enabled()
            && let Some(start) = schedule::last(&file.programs, &now, file.since)
            && file
                .active
                .as_ref()
                .is_none_or(|active| start.at > active.started)
        {
            self.begin(&start.program, start.at, start.until, false)
                .await
                .ok();
        }
        let file = self.store.get();
        let active = file.active.clone();
        let program = active
            .as_ref()
            .and_then(|a| file.program(&a.program))
            .cloned();
        let reason = match (&active, &program) {
            (Some(active), _) if !active.manual && !self.enabled() => Some(Reason::Off),
            (Some(_), None) => Some(Reason::Off),
            (Some(active), Some(_)) if active.until.is_some_and(|until| second >= until) => {
                Some(Reason::End)
            }
            _ => None,
        };
        if let Some(reason) = reason {
            self.write(None, second).await.ok();
            self.announce(reason);
        }
        match (active, program) {
            (Some(active), Some(program)) if reason.is_none() => {
                self.follow(out, &program, &active, second).await;
            }
            _ => self.release(out).await,
        }
        self.publish();
    }

    /// After a stop: the engine forgets what it showed, and stops the player
    /// when it started it. A show that a user started goes on.
    async fn release(&self, out: &impl Out) {
        let music = {
            let mut run = self.lock();
            run.waiting.clear();
            run.forced = None;
            run.shown = None;
            run.reclaim = false;
            std::mem::take(&mut run.music)
        };
        self.unsync(out).await;
        if music {
            out.stop().await;
        }
    }

    async fn follow(&self, out: &impl Out, program: &Program, active: &Active, second: i64) {
        self.shows(out, second).await;
        if std::mem::take(&mut self.lock().reclaim) {
            out.stop().await;
        }
        self.sync(out).await;
        let want = self.wanted(out, program, active, second).await;
        let shown = Shown {
            program: program.id.clone(),
            base: program.base.clone(),
            slot: want,
        };
        let (same, retry) = {
            let run = self.lock();
            let same = run.shown.as_ref().is_some_and(|old| {
                old.program == shown.program
                    && old.base == shown.base
                    && old.slot.scene == shown.slot.scene
                    && (old.slot.scene.is_none() || old.slot.from == shown.slot.from)
            });
            (same, !run.waiting.is_empty() && second >= run.retry)
        };
        let dirty = std::mem::take(&mut self.lock().dirty);
        if !same {
            self.show(out, program, shown, second).await;
        } else if !dirty.is_empty() {
            self.refresh(out, program, &dirty, second).await;
        } else if retry {
            self.again(out, program, second).await;
        }
    }

    /// The basic scene that shows on the lights: the base in place of a
    /// Stage scene when a user holds the player.
    fn basic_of(shown: &Shown) -> String {
        match &shown.slot.scene {
            Some(Scene::Basic { scene }) => scene.clone(),
            _ => shown.base.clone(),
        }
    }

    /// The program plays the Stage scene of the slot.
    fn plays_stage(&self, shown: &Shown) -> bool {
        matches!(shown.slot.scene, Some(Scene::Stage { .. }))
            && self.lock().hands.player().is_none()
    }

    /// Sends the scene that shows to `lights`, which a release or the level
    /// gave back. In a Stage scene, the player takes them back.
    async fn refresh(
        &self,
        out: &impl Out,
        program: &Program,
        lights: &BTreeSet<DeviceId>,
        second: i64,
    ) {
        let Some(shown) = self.lock().shown.clone() else {
            return;
        };
        if self.plays_stage(&shown) {
            return;
        }
        let Some(scene) = out.scene(&Self::basic_of(&shown)).await else {
            return;
        };
        let changes = self.ours(room_changes(&scene, &self.room(program)), Some(lights));
        let missed = out.lights(changes, program.transition_ms).await;
        let mut run = self.lock();
        for light in missed {
            if !run.waiting.contains(&light) {
                run.waiting.push(light);
            }
        }
        run.waiting.sort();
        run.retry = second + RETRY_S;
    }

    /// The slot of the timeline, in seconds since 1970.
    async fn planned(
        &self,
        out: &impl Out,
        program: &Program,
        active: &Active,
        second: i64,
    ) -> Slot {
        let stage = program
            .random
            .iter()
            .map(|r| &r.scene)
            .chain(program.timed.iter().map(|t| &t.scene))
            .any(|scene| matches!(scene, Scene::Stage { .. }));
        if stage && self.lock().lengths.is_none() {
            let lengths = out.lengths().await;
            self.lock().lengths = lengths;
        }
        let lengths = self.lock().lengths.clone().unwrap_or_default();
        let length = |scene: &Scene| lengths.get(scene).copied();
        let slot = plan::at(program, &length, active.seed, second - active.started);
        Slot {
            scene: slot.scene,
            from: slot.from + active.started,
            until: slot.until + active.started,
        }
    }

    /// A forced scene until its end, else the timeline.
    async fn wanted(
        &self,
        out: &impl Out,
        program: &Program,
        active: &Active,
        second: i64,
    ) -> Slot {
        let forced = self.lock().forced.clone();
        if let Some(mut forced) = forced {
            if forced.until == LENGTH_UNKNOWN {
                forced.until = self
                    .length_of(out, forced.scene.as_ref())
                    .await
                    .map_or(second, |seconds| forced.from + i64::from(seconds));
                self.lock().forced = Some(forced.clone());
            }
            if second < forced.until {
                return forced;
            }
            self.lock().forced = None;
        }
        self.planned(out, program, active, second).await
    }

    /// The length of a Stage scene, from the lengths of the library. The
    /// engine reads them again when they miss the scene.
    async fn length_of(&self, out: &impl Out, scene: Option<&Scene>) -> Option<u32> {
        let scene = scene?;
        let known = self
            .lock()
            .lengths
            .as_ref()
            .and_then(|lengths| lengths.get(scene).copied());
        if known.is_some() {
            return known;
        }
        let lengths = out.lengths().await;
        let found = lengths
            .as_ref()
            .and_then(|lengths| lengths.get(scene).copied());
        if lengths.is_some() {
            self.lock().lengths = lengths;
        }
        found
    }

    async fn show(&self, out: &impl Out, program: &Program, shown: Shown, second: i64) {
        let mut waiting = Vec::new();
        let player = self.lock().hands.player().is_none();
        let mut music = match &shown.slot.scene {
            Some(stage @ Scene::Stage { .. }) if player => {
                out.stage(stage, second - shown.slot.from).await
            }
            _ => false,
        };
        if !music && let Some(scene) = out.scene(&Self::basic_of(&shown)).await {
            if player {
                music = scene.get("track").is_some_and(serde_json::Value::is_string);
                out.music(&scene).await;
            }
            let lights = self.ours(room_changes(&scene, &self.room(program)), None);
            waiting = out.lights(lights, program.transition_ms).await;
        }
        let mut run = self.lock();
        run.music |= music;
        run.shown = Some(shown);
        run.waiting = waiting;
        run.retry = second + RETRY_S;
    }

    /// Sends the basic scene that shows again, to the lights that did not
    /// take it.
    async fn again(&self, out: &impl Out, program: &Program, second: i64) {
        let (shown, waiting) = {
            let run = self.lock();
            (run.shown.clone(), run.waiting.clone())
        };
        let Some(shown) = shown else {
            return;
        };
        if self.plays_stage(&shown) {
            return;
        }
        let mut missed = waiting.clone();
        if let Some(scene) = out.scene(&Self::basic_of(&shown)).await {
            let lights = self.ours(room_changes(&scene, &waiting), None);
            missed = out.lights(lights, program.transition_ms).await;
        }
        let mut run = self.lock();
        run.waiting = missed;
        run.retry = second + RETRY_S;
    }

    /// Publishes the status when it changed, and keeps the system awake
    /// while a program runs.
    pub(super) fn publish(&self) {
        let file = self.store.get();
        let mut status = self.idle_status();
        let mut run = self.lock();
        if let Some(active) = &file.active {
            status.state = State::Running;
            status.takeovers = run.hands.list().to_vec();
            status.player = run.hands.player().is_none();
            status.level = run.level.0;
            status.program = Some(active.program.clone());
            if let Some(shown) = &run.shown {
                status.scene.clone_from(&shown.slot.scene);
                status.ends = Some(shown.slot.until);
            }
            status.forced = run.forced.is_some();
            status.waiting.clone_from(&run.waiting);
        }
        let running = status.state == State::Running;
        if run.status.as_ref() == Some(&status) {
            return;
        }
        run.status = Some(status.clone());
        drop(run);
        self.awake.set(running);
        self.events
            .publish("autopilot", serde_json::json!({ "status": status }), None);
    }
}
