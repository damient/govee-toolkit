//! One tick of the engine: who holds the room, which program runs, and what
//! the room must show now. The engine sends only what changed, and sends
//! again to the lights that did not take the last change.

use super::engine::{Autopilot, LENGTH_UNKNOWN, Reason, Shown, State};
use super::model::{Active, Program, Scene};
use super::out::{Out, room_changes};
use super::plan::{self, Slot};
use super::schedule;
use crate::inproc::running;

/// The time from a send to a light that did not take it to the next send.
const RETRY_S: i64 = 10;

/// After a remote action that the player does not play, the program waits
/// this long from the last remote change, then shows its base scene again.
pub(crate) const HOLD_S: i64 = 300;

impl Autopilot {
    pub(crate) async fn tick(&self, out: &impl Out) {
        let now = self.clock.now();
        let second = now.timestamp().as_second();
        self.arbitrate(second).await;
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
            self.announce(reason, None);
        }
        match (active, program) {
            (Some(active), Some(program)) if reason.is_none() => {
                self.follow(out, &program, &active, second).await;
            }
            _ => self.release(out).await,
        }
        self.publish();
    }

    /// Handles a change by a user since the last tick.
    async fn arbitrate(&self, second: i64) {
        let touched = self.lock().touched.take();
        let Some(super::engine::Touch(client)) = touched else {
            return;
        };
        if self.store.get().active.is_none() {
            return;
        }
        if client.as_deref() == Some(crate::remote::REMOTE) {
            self.lock().held = Some(second);
            return;
        }
        self.write(None, second).await.ok();
        self.announce(Reason::Manual, client.as_deref());
    }

    /// After a stop: the engine forgets what it showed, and stops the player
    /// when it started it, unless a user took the room.
    async fn release(&self, out: &impl Out) {
        let (music, keep) = {
            let mut run = self.lock();
            run.waiting.clear();
            run.forced = None;
            run.shown = None;
            (
                std::mem::take(&mut run.music),
                std::mem::take(&mut run.keep),
            )
        };
        if music && !keep {
            out.stop().await;
        }
    }

    async fn follow(&self, out: &impl Out, program: &Program, active: &Active, second: i64) {
        let held = self.lock().held;
        if let Some(since) = held {
            if running(&out.player().await) || second < since + HOLD_S {
                return;
            }
            let want = self.planned(out, program, active, second).await;
            let mut run = self.lock();
            run.held = None;
            run.shown = None;
            run.forced = Some(Slot {
                scene: None,
                from: second,
                until: want.until,
            });
        }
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
        if !same {
            self.show(out, program, shown, second).await;
        } else if retry {
            self.again(out, program, second).await;
        }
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
        let mut music = match &shown.slot.scene {
            Some(stage @ Scene::Stage { .. }) => out.stage(stage, second - shown.slot.from).await,
            _ => false,
        };
        if !music {
            let id = match &shown.slot.scene {
                Some(Scene::Basic { scene }) => scene.as_str(),
                _ => program.base.as_str(),
            };
            if let Some(scene) = out.scene(id).await {
                music = scene.get("track").is_some_and(serde_json::Value::is_string);
                out.music(&scene).await;
                let lights = room_changes(&scene, &self.room(program));
                waiting = out.lights(lights, program.transition_ms).await;
            }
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
        let id = match &shown.slot.scene {
            Some(Scene::Basic { scene }) => scene.clone(),
            Some(Scene::Stage { .. }) => return,
            None => shown.base.clone(),
        };
        let mut missed = waiting.clone();
        if let Some(scene) = out.scene(&id).await {
            let lights = room_changes(&scene, &waiting);
            missed = out.lights(lights, program.transition_ms).await;
        }
        let mut run = self.lock();
        run.waiting = missed;
        run.retry = second + RETRY_S;
    }

    /// Publishes the status when it changed, and keeps the system awake
    /// while a program runs.
    fn publish(&self) {
        let file = self.store.get();
        let mut status = self.idle_status();
        let mut run = self.lock();
        if let Some(active) = &file.active {
            status.state = if run.held.is_some() {
                State::Suspended
            } else {
                State::Running
            };
            status.program = Some(active.program.clone());
            if let Some(shown) = &run.shown {
                status.scene.clone_from(&shown.slot.scene);
                status.ends = Some(shown.slot.until);
            }
            status.forced = run.forced.is_some();
            status.waiting.clone_from(&run.waiting);
        }
        let running = matches!(status.state, State::Running | State::Suspended);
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
