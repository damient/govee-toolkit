//! When the status request behind a command goes out.
//!
//! It waits until the commands to the device stop. A request between two
//! commands counts as one of them, and a device can drop the next one
//! (`docs/protocol/lan.md` 1, "Consecutive commands").

use std::net::SocketAddr;
use std::sync::{Arc, Weak};
use std::time::{Duration, Instant};

use super::shared::Shared;
use crate::codec::{Encoded, Mode};
use crate::transport::DeviceId;
use crate::transport::error::Result;

/// How long a verification waits behind the last command. It must be longer
/// than every command gap, and as long as the longest `status_settle_ms` of the
/// device files: an earlier answer carries the previous state.
pub(super) const VERIFY_DELAY: Duration = Duration::from_millis(400);

impl Shared {
    /// Where to send a command, and whether it pays for a verification.
    ///
    /// A command with no verification cancels the one that waits: it opens or
    /// feeds a segment stream, and an armed device answers no status.
    pub(super) fn route_command(
        &self,
        id: &DeviceId,
        now: Instant,
        verify: bool,
    ) -> Result<(SocketAddr, bool)> {
        let interval = if verify { self.verify_interval } else { None };
        self.devices
            .route_and_claim(id, Mode::Lan, now, interval, |tracked| {
                tracked.verify_at = verify.then(|| now + VERIFY_DELAY);
                SocketAddr::new(tracked.ip, self.endpoints.control_port)
            })
    }

    fn verify_at(&self, id: &DeviceId) -> Option<Instant> {
        self.devices.lock().ok()?.get(id)?.verify_at
    }
}

/// Request the status once the commands to `id` stop, or one verification
/// interval after `claimed_at`: commands that never stop must not hide a
/// device that is gone.
///
/// The wait holds no `Shared`, so a dropped transport frees its port at once.
pub(super) async fn verify(
    shared: Weak<Shared>,
    id: DeviceId,
    request: Arc<Encoded>,
    claimed_at: Instant,
) {
    loop {
        let wait = {
            let Some(shared) = shared.upgrade() else {
                return;
            };
            let Some(due) = shared.verify_at(&id) else {
                return;
            };
            let longest = shared.verify_interval.unwrap_or_default().max(VERIFY_DELAY);
            due.min(claimed_at + longest)
                .saturating_duration_since(Instant::now())
        };
        if wait.is_zero() {
            break;
        }
        tokio::time::sleep(wait).await;
    }
    if let Some(shared) = shared.upgrade() {
        // The breaker records the result and the event stream carries it.
        let _ = shared
            .request_status(&id, &request, shared.status_timeout)
            .await;
    }
}
