//! Everything driven by what arrives on the socket, plus the two background
//! loops that keep the device list current.
//!
//! Dispatch is by payload shape rather than by command name: this crate holds
//! no list of commands, because that list lives in `devices/*.yaml`.

use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};

use tokio::sync::broadcast;

use super::flight::Joined;
use super::shared::{Shared, Tracked};
use crate::codec::Mode;
use crate::lan::discovery::{DiscoveredDevice, scan_request};
use crate::lan::socket::{MAX_DATAGRAM, parse_reply};
use crate::transport::DeviceId;
use crate::transport::error::Result;
use crate::transport::events::{Change, Event};
use crate::transport::status::DeviceStatus;

impl Shared {
    pub(super) async fn scan(&self, window: Duration) -> Result<Vec<DiscoveredDevice>> {
        self.collect_replies(window, None).await
    }

    /// Look for one device, and stop at its reply.
    pub(super) async fn scan_for(
        &self,
        id: &DeviceId,
        window: Duration,
    ) -> Result<Option<DiscoveredDevice>> {
        let found = self.collect_replies(window, Some(id)).await?;
        Ok(found.into_iter().find(|device| &device.id == id))
    }

    /// Send one `scan` request, or join the one that is out, and read the
    /// replies until the scan ends.
    ///
    /// `until` names the device that ends the wait. Every reply is recorded
    /// whether or not it is that one, because it arrived.
    async fn collect_replies(
        &self,
        window: Duration,
        until: Option<&DeviceId>,
    ) -> Result<Vec<DiscoveredDevice>> {
        let mut closed = self.socket.closed()?;
        // Subscribe before the join: a reply between the two is in both.
        let mut replies = self.replies.subscribe();
        let Joined {
            deadline,
            send,
            mut found,
        } = self.flight.join(window);
        if send
            && let Err(e) = self
                .socket
                .send_to(&scan_request(), self.endpoints.scan_target)
                .await
        {
            self.flight.abandon(deadline);
            return Err(e);
        }

        let already = until.is_some_and(|id| found.contains_key(id));
        if !already {
            loop {
                let reply = tokio::select! {
                    biased;
                    reply = tokio::time::timeout_at(deadline, replies.recv()) => reply,
                    released = closed.released() => {
                        self.flight.abandon(deadline);
                        return Err(released);
                    }
                };
                match reply {
                    Ok(Ok(device)) => {
                        let wanted = until == Some(&device.id);
                        found.insert(device.id.clone(), device);
                        if wanted {
                            break;
                        }
                    }
                    // The scan's own record below holds what a slow reader
                    // misses.
                    Ok(Err(broadcast::error::RecvError::Lagged(_))) => {}
                    Ok(Err(broadcast::error::RecvError::Closed)) | Err(_) => break,
                }
            }
        }
        found.extend(self.flight.found(deadline));

        if !found.is_empty() {
            self.persist_cache();
        }
        Ok(found.into_values().collect())
    }

    /// Write the cache out without blocking the runtime.
    fn persist_cache(&self) {
        let Ok(cache) = self.cache.lock() else {
            return;
        };
        if cache.path().is_none() {
            return;
        }
        let cache = cache.clone();
        tokio::task::spawn_blocking(move || {
            if let Err(e) = cache.save() {
                tracing::warn!(error = %e, "could not write the device cache");
            }
        });
    }

    /// Route one datagram.
    ///
    /// A payload carrying an identity, an address and a SKU is a discovery
    /// reply; anything else from a known device is a status. That covers both
    /// `devStatus` and the undocumented `status` (`docs/protocol/lan.md`
    /// 2.2).
    fn dispatch(&self, from: SocketAddr, bytes: &[u8]) {
        let Some(reply) = parse_reply(from, bytes) else {
            return;
        };

        if let Some(device) = DiscoveredDevice::from_data(&reply.data) {
            self.register(&device);
            self.flight.record(&device);
            let _ = self.replies.send(device);
            return;
        }

        if !reply.data.is_object() {
            return;
        }
        let Some(id) = self.identify(from.ip()) else {
            tracing::debug!(%from, cmd = %reply.cmd, "reply from an address no device is known at");
            return;
        };

        let status = DeviceStatus::from_data(id, reply.data);
        self.devices.publish_status(&self.events, Mode::Lan, status);
    }

    /// Which device answers at this address. A scan over the tracked
    /// devices: a household holds a handful.
    fn identify(&self, ip: IpAddr) -> Option<DeviceId> {
        let devices = self.devices.lock().ok()?;
        devices
            .iter()
            .find(|(_, tracked)| tracked.ip == ip)
            .map(|(id, _)| id.clone())
    }

    /// Record a discovery reply and make the device sendable.
    fn register(&self, device: &DiscoveredDevice) {
        let change = {
            let Ok(mut cache) = self.cache.lock() else {
                return;
            };
            cache.record(device, SystemTime::now())
        };

        let tracked_before = {
            let Ok(mut devices) = self.devices.lock() else {
                return;
            };
            if let Some(tracked) = devices.get_mut(&device.id) {
                tracked.ip = device.ip;
                tracked.sku.clone_from(&device.sku);
                true
            } else {
                devices.insert(
                    device.id.clone(),
                    Tracked::new(device.ip, device.sku.clone(), self.policy),
                );
                false
            }
        };
        // A scan reply is an answer: it ends the `Down` cooldown of a device.
        if tracked_before {
            self.record(&device.id, true, Instant::now());
        }

        if change != Change::Refreshed {
            tracing::info!(id = %device.id, ip = %device.ip, sku = %device.sku, ?change, "device discovered");
        }
        let _ = self.events.send(Event::Discovered {
            mode: Mode::Lan,
            device: device.reported(&self.endpoints),
            change,
        });
    }

    /// Drop cached devices that have stopped answering scans.
    pub(super) fn forget_stale(&self, older_than: Duration) {
        let dropped = {
            let Ok(mut cache) = self.cache.lock() else {
                return;
            };
            cache.prune(SystemTime::now(), older_than)
        };
        if dropped.is_empty() {
            return;
        }
        if let Ok(mut devices) = self.devices.lock() {
            for device in &dropped {
                devices.remove(&device.id);
            }
        }
        for device in dropped {
            let _ = self.events.send(Event::Forgotten {
                mode: Mode::Lan,
                id: device.id,
            });
        }
        self.persist_cache();
    }
}

pub(super) async fn receive_loop(shared: Arc<Shared>) {
    let mut buf = vec![0u8; MAX_DATAGRAM];
    loop {
        match shared.socket.recv_from(&mut buf).await {
            Ok((read, from)) => {
                if let Some(bytes) = buf.get(..read) {
                    shared.dispatch(from, bytes);
                } else {
                    tracing::warn!(read, "a datagram larger than the buffer was truncated");
                }
            }
            Err(e) => {
                // The error is the socket's, not a device's, and an immediate
                // retry would spin. Slow down and keep going.
                tracing::warn!(error = %e, "the lan receive loop failed");
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
        }
    }
}

pub(super) async fn refresh_loop(
    shared: Arc<Shared>,
    interval: Duration,
    window: Duration,
    forget_after: Duration,
    scan_now: bool,
) {
    // The startup scan is the first tick. A reopen waits one interval: a
    // command never starts a scan.
    let first = tokio::time::Instant::now() + if scan_now { Duration::ZERO } else { interval };
    let mut ticker = tokio::time::interval_at(first, interval);
    ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    loop {
        ticker.tick().await;
        if let Err(e) = shared.scan(window).await {
            tracing::warn!(error = %e, "background scan failed");
        }
        shared.forget_stale(forget_after);
    }
}
