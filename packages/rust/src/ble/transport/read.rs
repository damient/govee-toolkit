//! Requests to a device, and the answers.
//!
//! A read is a run of exchanges: write a frame, wait for the notification its
//! `reply:` layout matches, write the next. The layout is the only
//! correlation, so an unmatched notification is skipped. Every caller sends
//! its own frames, since nothing tells two callers of one request apart.

use std::sync::Arc;
use std::time::{Duration, Instant};

use tokio::sync::broadcast::Receiver;

use super::shared::{Route, Shared};
use crate::ble::link::Link;
use crate::codec::reply::Layout;
use crate::codec::{Captured, Encoded, Mode};
use crate::transport::error::{Error, Result};
use crate::transport::status::DeviceStatus;
use crate::transport::{DeviceId, Reply};

impl Shared {
    /// Run every exchange the command declares and merge what they captured.
    /// For an [`Encoded::notice`], wait for the report and write nothing.
    ///
    /// # Errors
    ///
    /// [`Error::NoReplyLayout`] if the command declares no reply to read,
    /// [`Error::UnknownDevice`] or [`Error::Unavailable`] as for a write,
    /// [`Error::Io`] if the connection or a write fails, and
    /// [`Error::Unreachable`] if an exchange goes unanswered.
    pub(super) async fn read(
        &self,
        id: &DeviceId,
        request: &Encoded,
        timeout: Duration,
    ) -> Result<Reply> {
        if let Some(layout) = &request.notice {
            return self.listen(id, layout, timeout).await;
        }
        if !request.answers() {
            return Err(Error::NoReplyLayout {
                mode: Mode::Ble,
                reason: format!(
                    "`{}` declares no `reply:` layout, so there is nothing to read back",
                    request.cmd
                ),
            });
        }

        let route = self.route_and_claim(id, Instant::now(), false)?;
        let link = self.connect(id, &route).await?;

        let mut captured = Captured::new();
        // A frame that waits for no answer is a slice of a chunked transfer:
        // the next one keeps the pace of the send path.
        let mut unanswered = false;
        for (frame, layout) in request.exchanges() {
            if unanswered {
                tokio::time::sleep(self.options.chunk_gap).await;
            }
            unanswered = layout.is_none();
            // Subscribe before the write, or a reply that arrives first is
            // lost. A frame that expects none takes no receiver.
            let replies = layout.map(|_| link.replies());
            self.write_frame(id, &route, &link, &request.cmd, frame)
                .await?;
            let (Some(layout), Some(replies)) = (layout, replies) else {
                continue;
            };
            let Some(fields) = await_reply(replies, layout, &request.cmd, timeout).await else {
                self.record(id, false, Instant::now());
                return Err(Error::Unreachable {
                    id: id.clone(),
                    endpoint: route.endpoint,
                    timeout_ms: crate::transport::millis(timeout),
                });
            };
            captured.merge(fields);
        }

        self.record(id, true, Instant::now());
        Ok(Reply {
            id: id.clone(),
            fields: captured,
        })
    }

    async fn listen(&self, id: &DeviceId, layout: &Layout, timeout: Duration) -> Result<Reply> {
        let route = self.route_and_claim(id, Instant::now(), false)?;
        let link = self.connect(id, &route).await?;
        let Some(fields) = await_reply(link.replies(), layout, "", timeout).await else {
            return Err(Error::Unreachable {
                id: id.clone(),
                endpoint: route.endpoint,
                timeout_ms: crate::transport::millis(timeout),
            });
        };
        Ok(Reply {
            id: id.clone(),
            fields,
        })
    }

    /// Ask a device for its state and wait for the answer.
    ///
    /// The command's `reply:` layouts say which bytes carry what, and its
    /// argument roles say which of those the SDK models.
    ///
    /// # Errors
    ///
    /// As for [`Shared::read`].
    pub(super) async fn request_status(
        &self,
        id: &DeviceId,
        request: &Encoded,
        timeout: Duration,
    ) -> Result<DeviceStatus> {
        let reply = self.read(id, request, timeout).await?;
        let status = DeviceStatus::from_captured(id.clone(), &reply.fields, &request.roles);
        self.publish_status(status.clone());
        Ok(status)
    }

    /// Write one frame at the device's budget. A failed write drops the link.
    pub(super) async fn write_frame(
        &self,
        id: &DeviceId,
        route: &Route,
        link: &Arc<Link>,
        cmd: &str,
        frame: &[u8],
    ) -> Result<()> {
        route.pacer.acquire().await;
        if let Err(e) = link.write_frame(cmd, &route.endpoint, frame).await {
            self.record(id, false, Instant::now());
            self.links.forget(id, link).await;
            return Err(e);
        }
        Ok(())
    }
}

/// Wait for a notification the layout reads, or for the deadline.
async fn await_reply(
    mut replies: Receiver<Vec<u8>>,
    layout: &Layout,
    cmd: &str,
    timeout: Duration,
) -> Option<Captured> {
    tokio::time::timeout(timeout, async {
        loop {
            match replies.recv().await {
                Ok(bytes) => {
                    if let Ok(fields) = layout.read(cmd, &bytes) {
                        return Some(fields);
                    }
                }
                // The receiver lagged, or the link is gone: this exchange has
                // nothing left to wait for.
                Err(_) => return None,
            }
        }
    })
    .await
    .ok()
    .flatten()
}
