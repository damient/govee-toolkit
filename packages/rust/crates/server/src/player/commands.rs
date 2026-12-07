//! The native commands of a `cues` scene over `lan`, behind [`Commands`] so
//! that the session is tested without hardware. Each light has one queue:
//! its commands go in the order of the calls, and the stop goes after them.

use std::collections::BTreeMap;
use std::fmt;
use std::sync::{Arc, Mutex};

use govee_toolkit::{DeviceId, Govee, Verb};
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};

use super::deliver::{fault, lock, restore_verbs, send};
use super::engine::Fault;
use crate::change::Set;
use crate::devices::{MODE, Sdk};

/// The color that a light gets at the stop when it showed a scene or a
/// drawing and its state before `play` gave no color.
const WHITE: [u8; 3] = [255, 255, 255];

/// The output of a `cues` scene. Every call returns at once: the work that
/// waits on the network runs in the background, and a light that fails
/// shows in [`Commands::faults`] while the others go ahead.
pub(crate) trait Commands: Send + fmt::Debug {
    /// Reads the state of each light, to put it back at the stop.
    fn open(&mut self);
    /// Sends `set` to `device`, after what the light received before.
    fn send(&mut self, device: &str, set: Set);
    /// Puts each light back in its state before [`Commands::open`]. A light
    /// of `stored` gets a native color command as well.
    fn stop(&mut self, stored: &[String]);
    fn faults(&mut self) -> Vec<Fault>;
}

enum Job {
    Send(Set),
    Restore { stored: bool },
}

type Faults = Arc<Mutex<Vec<Fault>>>;

#[derive(Debug)]
pub(crate) struct LanCommands {
    sdk: Arc<Sdk>,
    devices: Vec<DeviceId>,
    queues: BTreeMap<String, UnboundedSender<Job>>,
    faults: Faults,
}

impl LanCommands {
    pub(crate) fn new(sdk: Arc<Sdk>, devices: Vec<DeviceId>) -> Self {
        Self {
            sdk,
            devices,
            queues: BTreeMap::new(),
            faults: Faults::default(),
        }
    }
}

/// The state of the light before `play`, as verbs: the power, and when it
/// is on, the brightness and the color or the white. `color` is the color
/// that `status` gave, on or off.
struct Saved {
    verbs: Vec<Verb>,
    color: Option<[u8; 3]>,
}

async fn saved(govee: &Govee, device: &DeviceId) -> Option<Saved> {
    let status = govee.device(device, Some(MODE)).ok()?.status().await.ok()?;
    Some(Saved {
        verbs: restore_verbs(&status),
        color: status.color,
    })
}

/// The verbs of the stop. A light that showed a scene or a drawing keeps
/// playing it until a native look command: it gets one before its power.
fn restore(saved: Option<Saved>, stored: bool) -> Vec<Verb> {
    let (mut verbs, color) = saved.map_or((Vec::new(), None), |s| (s.verbs, s.color));
    let native = verbs
        .iter()
        .any(|verb| matches!(verb, Verb::Color(_) | Verb::ColorTemp(_)));
    if stored && !native {
        let at = verbs
            .iter()
            .position(|verb| matches!(verb, Verb::Power(_)))
            .unwrap_or(verbs.len());
        verbs.insert(at, Verb::Color(color.unwrap_or(WHITE)));
    }
    verbs
}

/// One light: reads its state, sends each job in order, and ends after the
/// restore.
async fn worker(sdk: Arc<Sdk>, device: DeviceId, faults: Faults, mut jobs: UnboundedReceiver<Job>) {
    let govee = match sdk.get().await {
        Ok(govee) => govee,
        Err(error) => return fault(&faults, &device, &error),
    };
    let mut before = saved(&govee, &device).await;
    while let Some(job) = jobs.recv().await {
        match job {
            Job::Send(set) => {
                let colors = set.colors();
                send(&govee, &device, &faults, set.verbs(), colors.as_deref()).await;
            }
            Job::Restore { stored } => {
                let verbs = restore(before.take(), stored);
                if !verbs.is_empty() {
                    send(&govee, &device, &faults, verbs, None).await;
                }
                return;
            }
        }
    }
}

impl Commands for LanCommands {
    fn open(&mut self) {
        for device in &self.devices {
            let (queue, jobs) = unbounded_channel();
            let (sdk, faults) = (Arc::clone(&self.sdk), Arc::clone(&self.faults));
            tokio::spawn(worker(sdk, device.clone(), faults, jobs));
            self.queues.insert(device.to_string(), queue);
        }
    }

    fn send(&mut self, device: &str, set: Set) {
        if let Some(queue) = self.queues.get(device) {
            queue.send(Job::Send(set)).ok();
        }
    }

    fn stop(&mut self, stored: &[String]) {
        for (device, queue) in std::mem::take(&mut self.queues) {
            let stored = stored.contains(&device);
            queue.send(Job::Restore { stored }).ok();
        }
    }

    fn faults(&mut self) -> Vec<Fault> {
        std::mem::take(&mut *lock(&self.faults))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_light_that_showed_a_stored_look_gets_a_color_before_its_power() {
        let off = Saved {
            verbs: vec![Verb::Power(false)],
            color: Some([1, 2, 3]),
        };
        let verbs = restore(Some(off), true);
        assert!(matches!(
            verbs.as_slice(),
            [Verb::Color([1, 2, 3]), Verb::Power(false)]
        ));
        let on = Saved {
            verbs: vec![
                Verb::Brightness(40),
                Verb::ColorTemp(3000),
                Verb::Power(true),
            ],
            color: None,
        };
        assert_eq!(restore(Some(on), true).len(), 3);
        assert!(matches!(
            restore(None, true).as_slice(),
            [Verb::Color(WHITE)]
        ));
        assert_eq!(restore(None, false).len(), 0);
    }
}
