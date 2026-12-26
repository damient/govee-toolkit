//! The one `scan` request that is out at a time. A scan that starts while
//! another one runs, or within half a window after its end, sends nothing and
//! shares its replies.
//!
//! Every device answers every `scan` request. On two units, about half of the
//! status requests failed during 14 scans that started together, and none
//! during one scan. The half window catches a browser, which sends at most 6
//! requests to one host at a time and so starts its scans in waves.

use std::collections::BTreeMap;
use std::sync::Mutex;
use std::time::Duration;

use tokio::time::Instant;

use crate::lan::discovery::DiscoveredDevice;
use crate::transport::DeviceId;

struct Running {
    deadline: Instant,
    found: BTreeMap<DeviceId, DiscoveredDevice>,
}

/// What a caller of [`Flight::join`] does.
pub(super) struct Joined {
    pub(super) deadline: Instant,
    /// The caller sends the `scan` request: no scan was running.
    pub(super) send: bool,
    /// The replies that the running scan received before the caller joined.
    pub(super) found: BTreeMap<DeviceId, DiscoveredDevice>,
}

#[derive(Default)]
pub(super) struct Flight(Mutex<Option<Running>>);

impl Flight {
    /// Join the running scan, or start one that ends after `window`. A caller
    /// that joins gets the deadline of the running scan, which can be past.
    pub(super) fn join(&self, window: Duration) -> Joined {
        let now = Instant::now();
        let Ok(mut running) = self.0.lock() else {
            return Joined {
                deadline: now + window,
                send: true,
                found: BTreeMap::new(),
            };
        };
        if let Some(current) = running
            .as_ref()
            .filter(|current| now < current.deadline + window / 2)
        {
            return Joined {
                deadline: current.deadline,
                send: false,
                found: current.found.clone(),
            };
        }
        let deadline = now + window;
        *running = Some(Running {
            deadline,
            found: BTreeMap::new(),
        });
        Joined {
            deadline,
            send: true,
            found: BTreeMap::new(),
        }
    }

    /// Record a discovery reply against the running scan.
    pub(super) fn record(&self, device: &DiscoveredDevice) {
        let Ok(mut running) = self.0.lock() else {
            return;
        };
        if let Some(current) = running
            .as_mut()
            .filter(|current| current.deadline > Instant::now())
        {
            current.found.insert(device.id.clone(), device.clone());
        }
    }

    /// The replies of the scan that ends at `deadline`, or none when another
    /// scan took its place.
    pub(super) fn found(&self, deadline: Instant) -> BTreeMap<DeviceId, DiscoveredDevice> {
        self.0
            .lock()
            .ok()
            .and_then(|running| {
                running
                    .as_ref()
                    .filter(|current| current.deadline == deadline)
                    .map(|current| current.found.clone())
            })
            .unwrap_or_default()
    }

    /// End the scan that ends at `deadline`: its request did not go out, or
    /// a close cut its replies.
    pub(super) fn abandon(&self, deadline: Instant) {
        if let Ok(mut running) = self.0.lock()
            && running
                .as_ref()
                .is_some_and(|current| current.deadline == deadline)
        {
            *running = None;
        }
    }
}
