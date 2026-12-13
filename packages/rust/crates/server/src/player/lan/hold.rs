//! The lights that a user holds while the scene plays: a light that leaves
//! the scene closes its stream and keeps what the user sends it.

use std::sync::Arc;

use govee_toolkit::Verb;
use tokio::task::JoinHandle;

use super::open::{Opening, open_one};
use super::{Intro, Lan, Saved};
use crate::player::deliver::lock;
use crate::player::engine::{Hold, Holds};
use crate::player::lights::LightPlan;

/// A light out of the scene keeps its state at the stop, and a light whose
/// level a user holds keeps that level.
pub(super) fn keep_held(saved: &mut Vec<Saved>, holds: &Holds) {
    saved.retain(|light| holds.get(&light.device) != Some(&Hold::Out));
    for light in saved.iter_mut() {
        if holds.get(&light.device) == Some(&Hold::Level) {
            light
                .verbs
                .retain(|verb| !matches!(verb, Verb::Brightness(_)));
        }
    }
}

impl Lan {
    pub(super) fn apply_holds(&mut self, holds: &Holds, level: u8) -> Vec<JoinHandle<()>> {
        let relevel = level != self.level;
        self.level = level;
        let mut closing = Vec::new();
        let plans = Arc::clone(&self.plans);
        for (index, plan) in plans.iter().enumerate() {
            let before = self.held(plan);
            let after = holds.get(&plan.device).copied();
            match (before, after) {
                (Some(Hold::Out), Some(Hold::Out)) => {}
                (_, Some(Hold::Out)) => closing.extend(self.leave(index, plan)),
                (Some(Hold::Out), _) => self.come_back(index, plan, after),
                _ => {}
            }
            if let Some(light) = self.lights.get_mut(index) {
                light.dim = after.is_none() && (light.dim || before.is_some() || relevel);
            }
        }
        self.held.clone_from(holds);
        closing
    }

    /// Closes the stream of the light and forgets its state before the
    /// scene: the stop does not put it back.
    fn leave(&mut self, index: usize, plan: &LightPlan) -> Option<JoinHandle<()>> {
        lock(&self.shared.out).insert(plan.device.clone());
        lock(&self.shared.saved).retain(|light| light.device != plan.device);
        let stream = lock(&self.shared.slots).get_mut(index).and_then(|slot| {
            slot.look = None;
            slot.stream.take()
        })?;
        Some(tokio::spawn(async move {
            let _ = stream.close().await;
        }))
    }

    /// Opens the light again, into the scene at once.
    fn come_back(&mut self, index: usize, plan: &LightPlan, after: Option<Hold>) {
        lock(&self.shared.out).remove(&plan.device);
        if let Some(slot) = lock(&self.shared.slots).get_mut(index) {
            slot.intro = Intro::Scene;
        }
        if let Some(light) = self.lights.get_mut(index) {
            light.reset(after.is_none());
        }
        let Some(govee) = lock(&self.shared.govee).clone() else {
            return;
        };
        let opening = Opening {
            blackout: false,
            fades: false,
            look: None,
            library: None,
        };
        let shared = Arc::clone(&self.shared);
        tokio::spawn(open_one(shared, govee, index, plan.clone(), opening));
    }
}
