//! Autopilot sets the holds. `POST /api/apply` claims a light before it sends.

use govee_toolkit::DeviceId;
use tokio::task::JoinHandle;

use super::engine::{Hold, Holds};
use super::{Player, Status};

impl Player {
    /// `None` when the program stops: the lights out of the scene stay out. A
    /// claim stays until `holds` carries it, so older holds of Autopilot do not
    /// put the light back in the scene.
    pub(crate) fn set_holds(&self, holds: Option<Holds>, level: u8) -> Option<JoinHandle<()>> {
        let mut inner = self.inner();
        let Some(mut holds) = holds else {
            inner.holds = None;
            inner.claims.clear();
            return None;
        };
        inner
            .claims
            .retain(|id, claim| match (holds.get(id), *claim) {
                (Some(Hold::Out), _) | (Some(Hold::Level), Hold::Level) => false,
                _ => {
                    holds.insert(id.clone(), *claim);
                    true
                }
            });
        inner.holds = Some((holds.clone(), level));
        inner.session.as_mut()?.hold(&holds, level)
    }

    /// Call it before a change by a user reaches `ids`.
    pub(crate) fn claim(&self, ids: &[DeviceId], hold: Hold) -> Option<JoinHandle<()>> {
        let mut inner = self.inner();
        if !matches!(inner.status, Status::Playing | Status::Paused) {
            return None;
        }
        let (holds, level) = inner.holds.as_mut()?;
        let mut changed = Vec::new();
        for id in ids {
            let now = holds.get(id).copied();
            let next = match (now, hold) {
                (Some(Hold::Out), _) | (_, Hold::Out) => Hold::Out,
                (Some(Hold::Level) | None, Hold::Level) => Hold::Level,
            };
            if now != Some(next) {
                holds.insert(id.clone(), next);
                changed.push((id.clone(), next));
            }
        }
        if changed.is_empty() {
            return None;
        }
        let (holds, level) = (holds.clone(), *level);
        inner.claims.extend(changed);
        inner.session.as_mut()?.hold(&holds, level)
    }

    /// The next holds of Autopilot put `ids` back in the scene.
    pub(crate) fn unclaim(&self, ids: &[&DeviceId]) {
        let mut inner = self.inner();
        for id in ids {
            inner.claims.remove(*id);
        }
    }
}
