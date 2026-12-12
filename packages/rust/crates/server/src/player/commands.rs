//! The native commands of a `cues` scene over `lan`. Each light has one
//! queue: its commands go in the order of the calls, and the stop goes last.

use std::collections::BTreeMap;
use std::fmt;
use std::sync::{Arc, Mutex};

use govee_toolkit::{DeviceId, Govee, Verb};
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};

use super::deliver::{fault, lock, restore_verbs, send};
use super::engine::{Fault, Hold, Holds};
use crate::change::Set;
use crate::devices::{MODE, Sdk};

const WHITE: [u8; 3] = [255, 255, 255];

/// Every call returns at once. A light that fails shows in
/// [`Commands::faults`], and the others go ahead.
pub(crate) trait Commands: Send + fmt::Debug {
    /// Reads the state of each light, to put it back at the stop.
    fn open(&mut self);
    fn send(&mut self, device: &str, set: Set);
    /// A light of `stored` also gets a native color command. A light of
    /// `holds` keeps what the user gave it.
    fn stop(&mut self, stored: &[String], holds: &Holds);
    fn faults(&mut self) -> Vec<Fault>;
}

enum Job {
    Send(Set),
    Restore { stored: bool, hold: Option<Hold> },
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

/// `color` is the color that `status` gave, also when the light is off.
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

/// A light that showed a scene or a drawing plays it until a native look
/// command, so the stop sends one before the power.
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
            Job::Restore { stored, hold } => {
                let mut verbs = match hold {
                    Some(Hold::Out) => return,
                    Some(Hold::Level) | None => restore(before.take(), stored),
                };
                if hold == Some(Hold::Level) {
                    verbs.retain(|verb| !matches!(verb, Verb::Brightness(_)));
                }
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

    fn stop(&mut self, stored: &[String], holds: &Holds) {
        for (device, queue) in std::mem::take(&mut self.queues) {
            let hold = holds.get(&DeviceId::new(&device)).copied();
            let stored = stored.contains(&device);
            queue.send(Job::Restore { stored, hold }).ok();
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
