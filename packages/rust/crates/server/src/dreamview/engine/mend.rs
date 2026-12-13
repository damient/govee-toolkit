//! The wait after a fault that can pass: a sleep, a lock, a display or a
//! network that comes back. The engine keeps the run and retries.

use std::sync::Arc;
use std::time::{Duration, SystemTime};

use futures_util::future::join_all;
use tokio::time::Instant;

use super::{Engine, FRAME_HZ, Feed, start_feed};
use crate::dreamview::Fault;
use crate::dreamview::browser::BROWSER;
use crate::dreamview::color::BLACK;
use crate::dreamview::rig::{Light, LightState, Sink};
use crate::dreamview::settings::Mode;
use crate::dreamview::source::FaultKind;

/// How long the engine retries before it reports the fault.
const PATIENCE: Duration = Duration::from_secs(30);
/// The pause between two tries of a capture.
pub(super) const FEED_RETRY: Duration = Duration::from_secs(1);
/// The pause between two tries of a light.
pub(super) const LIGHT_RETRY: Duration = Duration::from_secs(2);
/// The pause between two reads of the lock state.
const LOCK_CHECK: Duration = Duration::from_millis(500);
/// A gap between two ticks that only a sleep of the computer explains.
const SLEEP_GAP: Duration = Duration::from_secs(5);
/// The time that a stream gets to close before the engine opens it again.
const CLOSE_TIME: Duration = Duration::from_secs(3);

/// A capture that stops on a fault of these kinds can start again. A refused
/// permission or a missing platform cannot.
pub(super) fn passes(kind: FaultKind) -> bool {
    matches!(kind, FaultKind::Failed | FaultKind::NoDevice)
}

/// Whether the wall clock jumped over a sleep. The monotonic clock stops
/// during a sleep on some systems, so the wall clock tells.
pub(super) fn slept(before: SystemTime, now: SystemTime) -> bool {
    now.duration_since(before).is_ok_and(|gap| gap >= SLEEP_GAP)
}

/// A source or a light that is out, and when to try it again.
#[derive(Debug, Clone)]
pub(super) struct Wait {
    fault: Fault,
    since: Instant,
    next: Instant,
}

impl Wait {
    /// The first try comes at `now + delay`.
    pub(super) fn new(fault: Fault, now: Instant, delay: Duration) -> Self {
        Self {
            fault,
            since: now,
            next: now + delay,
        }
    }

    pub(super) fn due(&self, now: Instant) -> bool {
        now >= self.next
    }

    pub(super) fn failed(&mut self, fault: Fault, now: Instant, delay: Duration) {
        self.fault = fault;
        self.next = now + delay;
    }

    pub(super) fn expired(&self, now: Instant) -> bool {
        now.duration_since(self.since) >= PATIENCE
    }
}

impl Engine {
    /// Copies the state of each light into the status.
    pub(super) fn publish(&self) {
        let lights: Vec<Light> = self.parts.outs.iter().map(|o| o.light.clone()).collect();
        self.parts.shared.update(|status| {
            for light in &mut status.lights {
                if let Some(now) = lights.iter().find(|l| l.device == light.device) {
                    light.clone_from(now);
                }
            }
        });
    }

    /// Whether the session is locked. The system answers at most twice a
    /// second.
    pub(super) fn locked(&mut self) -> bool {
        let now = Instant::now();
        if now.duration_since(self.checked) >= LOCK_CHECK {
            self.checked = now;
            self.lock = self.parts.sources.session_locked();
        }
        self.lock
    }

    /// Black on every light while the source is out.
    pub(super) fn dark(&mut self) {
        for out in &mut self.parts.outs {
            let zones = out.light.zones.unwrap_or(0);
            out.colors.clear();
            out.colors.resize(zones, BLACK);
        }
        let settings = Arc::clone(&self.parts.settings);
        self.send(&settings, None);
    }

    /// A tick that the computer slept through: the capture and the streams
    /// may be gone, and a light may have left its channel.
    pub(super) async fn resume(&mut self, now: Instant) {
        let fault = Fault::new("sleep", "the computer slept");
        self.lost
            .get_or_insert_with(|| Wait::new(fault.clone(), now, Duration::ZERO));
        let mut closing = Vec::new();
        for out in &mut self.parts.outs {
            if let Some(sink) = out.sink.take() {
                closing.push(sink);
            }
            out.light.state = LightState::Unreachable;
            out.wait = Some(Wait::new(fault.clone(), now, Duration::ZERO));
        }
        let closed = join_all(closing.into_iter().map(Sink::close));
        let _ = tokio::time::timeout(CLOSE_TIME, closed).await;
        self.publish();
    }

    /// Tries the lost capture and the lost lights that are due. The fault
    /// that outlasts the patience stops the run.
    pub(super) async fn mend(&mut self, now: Instant) -> Result<(), Fault> {
        if self.lost.as_ref().is_some_and(|wait| wait.due(now)) {
            match self.reopen_feed().await {
                Ok(()) => self.lost = None,
                Err(fault) => {
                    if let Some(wait) = &mut self.lost {
                        wait.failed(fault, now, FEED_RETRY);
                    }
                }
            }
        }
        if let Some(wait) = self.lost.as_ref().filter(|wait| wait.expired(now)) {
            return Err(wait.fault.clone());
        }
        let mut changed = false;
        for index in 0..self.parts.outs.len() {
            changed |= self.reopen_light(index, now).await;
        }
        if changed {
            self.publish();
        }
        let dead = |out: &super::Out| {
            out.sink.is_none() && out.wait.as_ref().is_none_or(|wait| wait.expired(now))
        };
        if self.parts.outs.iter().all(dead) {
            return Err(Fault::new("no_lights", "every light stopped answering"));
        }
        Ok(())
    }

    async fn reopen_feed(&mut self) -> Result<(), Fault> {
        let mut settings = (*self.parts.settings).clone();
        let gone = self
            .lost
            .as_ref()
            .is_some_and(|wait| wait.fault.code == "no_device");
        // The display went away: the main display takes over until the next
        // start. A browser screen has no substitute: the run waits for it.
        let browser = settings.screen.display.as_deref() == Some(BROWSER);
        if gone && !browser && settings.screen.display.take().is_some() {
            tracing::warn!("DreamView falls back to the main display");
        }
        let mode = match self.parts.feed {
            Feed::Screen(_) => Mode::Screen,
            Feed::Audio(_) => Mode::Music,
        };
        self.parts.feed = start_feed(&self.parts.sources, mode, &settings, FRAME_HZ).await?;
        self.content = None;
        Ok(())
    }

    /// Returns whether the light came back.
    async fn reopen_light(&mut self, index: usize, now: Instant) -> bool {
        let hz = f64::from(FRAME_HZ);
        let Some(out) = self.parts.outs.get_mut(index) else {
            return false;
        };
        let due = out.sink.is_none() && out.wait.as_ref().is_some_and(|wait| wait.due(now));
        if !due {
            return false;
        }
        match self.parts.rig.open(&out.light, hz).await {
            Ok(sink) => {
                out.light.state = LightState::Ok;
                out.light.error = None;
                out.light.rate_hz = Some(sink.rate_hz());
                out.sink = Some(sink);
                out.wait = None;
                true
            }
            Err(error) => {
                let fault = Fault::new("stream", error.clone());
                if let Some(wait) = &mut out.wait {
                    wait.failed(fault, now, LIGHT_RETRY);
                }
                out.light.error = Some(error);
                false
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fault() -> Fault {
        Fault::new("capture", "gone")
    }

    #[test]
    fn a_wait_is_due_after_its_delay() {
        let now = Instant::now();
        let wait = Wait::new(fault(), now, Duration::from_secs(1));
        assert!(!wait.due(now));
        assert!(wait.due(now + Duration::from_secs(1)));
    }

    #[test]
    fn a_failed_try_moves_the_next_one() {
        let now = Instant::now();
        let mut wait = Wait::new(fault(), now, Duration::ZERO);
        let later = now + Duration::from_secs(10);
        wait.failed(fault(), later, FEED_RETRY);
        assert!(!wait.due(later));
        assert!(wait.due(later + FEED_RETRY));
    }

    #[test]
    fn a_wait_expires_after_the_patience() {
        let now = Instant::now();
        let wait = Wait::new(fault(), now, Duration::ZERO);
        assert!(!wait.expired(now + PATIENCE - Duration::from_secs(1)));
        assert!(wait.expired(now + PATIENCE));
    }

    #[test]
    fn only_a_gap_of_seconds_is_a_sleep() {
        let before = SystemTime::now();
        assert!(!slept(before, before + Duration::from_millis(100)));
        assert!(slept(before, before + Duration::from_secs(8)));
        assert!(!slept(before + Duration::from_secs(8), before));
    }

    #[test]
    fn a_permission_fault_does_not_pass() {
        assert!(passes(FaultKind::Failed));
        assert!(passes(FaultKind::NoDevice));
        assert!(!passes(FaultKind::Permission));
        assert!(!passes(FaultKind::Unsupported));
    }
}
