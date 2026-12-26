//! One connection to one device: the two characteristics, and the replies.
//!
//! Replies carry no request id, so a caller subscribes before it writes and
//! matches the answer against its command's `reply:` layout.
//!
//! On a link that advertises the encoding flag, [`session`] runs the handshake
//! and every frame of [`FRAME_LEN`] is encoded and decoded here, so the layouts
//! above this module read plaintext either way. The host colour channel stays
//! in the clear, both ways (`docs/protocol/ble.md` 9).

use std::sync::{Arc, OnceLock};
use std::time::Duration;

use futures_util::StreamExt as _;
use tokio::sync::broadcast;
use tokio::task::JoinHandle;

use crate::ble::encode::Codec;
use crate::ble::wire::{NoRadio, Peripheral};
use crate::ble::{
    FRAME_LEN, HOST_COLOR_PROTYPE, NOTIFY_CHARACTERISTIC, WRITE_CHARACTERISTIC, session,
};
use crate::transport::error::{Error, Result};

/// How many replies a subscriber may fall behind by before losing the oldest.
const REPLY_BACKLOG: usize = 32;

/// The longest wait for the platform to close a link.
const DISCONNECT_TIMEOUT: Duration = Duration::from_secs(2);

/// The notification task, stopped when the link is dropped.
#[derive(Debug)]
struct Listener(JoinHandle<()>);

impl Drop for Listener {
    fn drop(&mut self) {
        self.0.abort();
    }
}

#[derive(Debug)]
pub(crate) struct Link {
    peripheral: Arc<dyn Peripheral>,
    endpoint: String,
    replies: broadcast::Sender<Vec<u8>>,
    /// The session codec, once the handshake has run. Empty on a plaintext
    /// link. Shared with the listener, which decodes replies under it.
    session: Arc<OnceLock<Codec>>,
    _listener: Listener,
}

impl Link {
    /// Connect, discover the service, subscribe to notifications, and run the
    /// handshake if `encoded`.
    ///
    /// # Errors
    ///
    /// [`Error::Io`] if the device refuses the connection, if service
    /// discovery fails, if it does not carry the characteristics this
    /// protocol needs, or if it does not answer a step of the handshake
    /// within `handshake_timeout`.
    pub(crate) async fn open(
        peripheral: Arc<dyn Peripheral>,
        endpoint: &str,
        encoded: bool,
        handshake_timeout: Duration,
    ) -> Result<Self> {
        if !peripheral
            .is_connected()
            .await
            .map_err(|e| adapter(endpoint, "reading the connection state", e))?
        {
            peripheral
                .connect()
                .await
                .map_err(|e| adapter(endpoint, "connecting", e))?;
        }
        let characteristics = peripheral
            .discover()
            .await
            .map_err(|e| adapter(endpoint, "discovering services", e))?;
        for uuid in [WRITE_CHARACTERISTIC, NOTIFY_CHARACTERISTIC] {
            if !characteristics.contains(&uuid) {
                return Err(Error::io(
                    format!("{endpoint}: the device carries no characteristic {uuid}"),
                    std::io::ErrorKind::Unsupported.into(),
                ));
            }
        }

        let mut stream = peripheral
            .subscribe(NOTIFY_CHARACTERISTIC)
            .await
            .map_err(|e| adapter(endpoint, "subscribing to notifications", e))?;

        let (replies, _) = broadcast::channel(REPLY_BACKLOG);
        let publish = replies.clone();
        let session: Arc<OnceLock<Codec>> = Arc::new(OnceLock::new());
        let decoder = Arc::clone(&session);
        let listener = Listener(tokio::spawn(async move {
            while let Some(frame) = stream.next().await {
                let frame = match decoder.get() {
                    Some(codec) if frame.len() == FRAME_LEN => codec.decode(&frame),
                    _ => frame,
                };
                let _ = publish.send(frame);
            }
        }));

        if encoded {
            // Subscribed before the request goes out; the answer is immediate.
            let mut raw = replies.subscribe();
            let codec = session::establish(peripheral.as_ref(), &mut raw, handshake_timeout)
                .await
                .map_err(|e| adapter(endpoint, "opening the encoded link", e))?;
            let _ = session.set(codec);
        }

        Ok(Self {
            peripheral,
            endpoint: endpoint.to_owned(),
            replies,
            session,
            _listener: listener,
        })
    }

    /// Subscribe before you write the request, or a reply that arrives first
    /// is missed.
    pub(crate) fn replies(&self) -> broadcast::Receiver<Vec<u8>> {
        self.replies.subscribe()
    }

    /// Write one frame, without waiting for a response. On an encoded link a
    /// frame of [`FRAME_LEN`] goes out encoded under the session seed, and a
    /// host colour frame goes out as it is.
    ///
    /// # Errors
    ///
    /// [`Error::Serialize`] if the frame is not the one length this wire
    /// carries, or [`Error::Io`] if the write fails.
    pub(crate) async fn write_frame(&self, cmd: &str, endpoint: &str, frame: &[u8]) -> Result<()> {
        check_length(cmd, frame)?;
        let out;
        let wire = match self.session.get() {
            Some(codec) if !in_clear(frame) => {
                out = codec.encode(frame);
                out.as_slice()
            }
            _ => frame,
        };
        self.peripheral
            .write(WRITE_CHARACTERISTIC, wire)
            .await
            .map_err(|e| adapter(endpoint, "writing a frame", e))
    }

    /// Close the connection, if the platform still holds it. A caller that
    /// shares this link loses it too.
    pub(crate) async fn close(&self) {
        // macOS can leave a disconnection of a closed link with no answer.
        let closing = async {
            if self.peripheral.is_connected().await? {
                self.peripheral.disconnect().await?;
            }
            Ok(())
        };
        bounded(&self.endpoint, closing).await;
    }
}

/// Close what a failed [`Link::open`] left connected, or still connecting. The
/// next open skips the connection on a peripheral that is still connected.
pub(crate) async fn hang_up(peripheral: &dyn Peripheral, endpoint: &str) {
    bounded(endpoint, peripheral.disconnect()).await;
}

/// The caller has nothing to do about a failure, so it goes to the log.
async fn bounded(endpoint: &str, closing: impl Future<Output = std::io::Result<()>>) {
    match tokio::time::timeout(DISCONNECT_TIMEOUT, closing).await {
        Ok(Ok(())) => {}
        Ok(Err(error)) => tracing::debug!(endpoint, %error, "the disconnection failed"),
        Err(_) => tracing::debug!(endpoint, "the disconnection got no answer"),
    }
}

/// The host colour frame: shorter than [`FRAME_LEN`], under
/// [`HOST_COLOR_PROTYPE`]. An encoded link sends it as it is.
fn in_clear(frame: &[u8]) -> bool {
    frame.first() == Some(&HOST_COLOR_PROTYPE) && frame.len() < FRAME_LEN
}

/// Refuse a frame this wire cannot carry: [`FRAME_LEN`] bytes, or the shorter
/// host colour frame under [`HOST_COLOR_PROTYPE`].
///
/// # Errors
///
/// [`Error::Serialize`] for any other length. A short frame padded here would
/// reach the device as a command nobody wrote.
pub(crate) fn check_length(cmd: &str, frame: &[u8]) -> Result<()> {
    if frame.len() == FRAME_LEN || in_clear(frame) {
        return Ok(());
    }
    Err(Error::Serialize {
        cmd: cmd.to_owned(),
        reason: format!(
            "the frame is {} bytes; this wire carries {FRAME_LEN}, or fewer under proType {HOST_COLOR_PROTYPE:#04x}",
            frame.len()
        ),
    })
}

pub(crate) fn adapter(endpoint: &str, doing: &str, source: std::io::Error) -> Error {
    let context = format!("{endpoint}: {doing}");
    if matches!(source.get_ref(), Some(e) if e.is::<NoRadio>()) {
        Error::NoRadio { context, source }
    } else {
        Error::io(context, source)
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

    use super::*;

    #[test]
    fn a_radio_that_is_off_is_no_radio() {
        let off = std::io::Error::other(NoRadio("off".to_owned()));
        assert_eq!(adapter("ble", "starting a scan", off).code(), "no_radio");
        let other = std::io::Error::other("busy");
        assert_eq!(adapter("ble", "starting a scan", other).code(), "io");
    }

    #[test]
    fn only_a_frame_of_the_one_length_is_written() {
        assert!(check_length("power", &[0; FRAME_LEN]).is_ok());
        for len in [0, FRAME_LEN - 1, FRAME_LEN + 1] {
            let error = check_length("power", &vec![0; len]).expect_err("the wrong length");
            assert_eq!(error.code(), "serialize");
        }
    }

    #[test]
    fn a_short_host_color_frame_is_written_as_it_is() {
        assert!(check_length("color", &[HOST_COLOR_PROTYPE, 0x02, 0x83, 0, 0, 0, 0x2a]).is_ok());
        let long = vec![HOST_COLOR_PROTYPE; FRAME_LEN + 1];
        let error = check_length("color", &long).expect_err("past the one length");
        assert_eq!(error.code(), "serialize");
    }
}
