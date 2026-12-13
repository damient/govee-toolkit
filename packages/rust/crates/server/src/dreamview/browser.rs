//! The screen of a browser, for a server with no screen of its own. Studio
//! sends it over `GET /api/dreamview/screen`. `docs/dreamview.md`,
//! "Browser screen".

use std::sync::{Arc, Mutex};

use axum::extract::State;
use axum::extract::ws::{CloseFrame, Message, WebSocket, WebSocketUpgrade};
use axum::response::Response;
use serde_json::json;
use tokio::sync::watch;

use super::DreamView;
use super::source::{
    Access, AudioDevice, AudioFeed, AudioSource, CaptureError, Display, FaultKind, Frame, Image,
    ScreenFeed, ScreenOptions, Sources,
};
use crate::sync::lock;

/// The `screen.display` of the settings that reads the screen of a browser.
pub(crate) const BROWSER: &str = "browser";

/// The longest side of a frame, in pixels: the largest capture width.
const MAX_SIDE: u32 = 512;

/// The close code of WebSocket for a message that breaks the protocol.
const POLICY: u16 = 1008;

/// What the server asks of the browser that holds the link.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
struct Ask {
    /// Grows at each new link. A link with a lower number closes.
    link: u64,
    /// `None` while no capture reads the frames: the browser sends none.
    width: Option<u32>,
    fps: u32,
}

#[derive(Debug, Default)]
struct Slot {
    /// The link that sends the frames.
    open: Option<u64>,
    frame: Option<Frame>,
    seq: u64,
    /// The feeds that read the frames: the run and the preview.
    readers: usize,
}

/// The newest frame of the browser that holds the link. One browser at a
/// time: a new link replaces the one before.
#[derive(Debug)]
pub(crate) struct Relay {
    slot: Mutex<Slot>,
    ask: watch::Sender<Ask>,
}

impl Default for Relay {
    fn default() -> Self {
        Self {
            slot: Mutex::default(),
            ask: watch::Sender::new(Ask::default()),
        }
    }
}

impl Relay {
    fn link(&self) -> u64 {
        let link = self.ask.borrow().link + 1;
        let mut slot = lock(&self.slot);
        slot.open = Some(link);
        slot.frame = None;
        drop(slot);
        self.ask.send_modify(|ask| ask.link = link);
        link
    }

    fn unlink(&self, link: u64) {
        let mut slot = lock(&self.slot);
        if slot.open == Some(link) {
            slot.open = None;
            slot.frame = None;
        }
    }

    fn push(&self, link: u64, image: Image) {
        let mut slot = lock(&self.slot);
        if slot.open == Some(link) {
            slot.seq += 1;
            slot.frame = Some(Frame {
                seq: slot.seq,
                image: Arc::new(image),
            });
        }
    }

    /// `no_device` while no browser holds the link.
    fn feed(
        self: &Arc<Self>,
        options: &ScreenOptions,
    ) -> Result<Box<dyn ScreenFeed>, CaptureError> {
        let mut slot = lock(&self.slot);
        let Some(link) = slot.open else {
            return Err(CaptureError::new(
                FaultKind::NoDevice,
                "no browser shares its screen",
            ));
        };
        slot.readers += 1;
        drop(slot);
        self.ask.send_modify(|ask| {
            ask.width = Some(ask.width.map_or(options.width, |w| w.max(options.width)));
            ask.fps = ask.fps.max(options.fps);
        });
        Ok(Box::new(Feed {
            relay: Arc::clone(self),
            link,
        }))
    }

    fn reading(&self) -> bool {
        lock(&self.slot).readers > 0
    }
}

struct Feed {
    relay: Arc<Relay>,
    link: u64,
}

impl ScreenFeed for Feed {
    fn latest(&self) -> Option<Frame> {
        let slot = lock(&self.relay.slot);
        if slot.open == Some(self.link) {
            slot.frame.clone()
        } else {
            None
        }
    }

    /// `capture`, a fault that passes: a link that drops can come back. A
    /// `no_device` would make the engine fall back to a display of the server.
    fn fault(&self) -> Option<CaptureError> {
        (lock(&self.relay.slot).open != Some(self.link))
            .then(|| CaptureError::new(FaultKind::Failed, "the browser stopped sharing its screen"))
    }
}

impl Drop for Feed {
    fn drop(&mut self) {
        let mut slot = lock(&self.relay.slot);
        slot.readers = slot.readers.saturating_sub(1);
        let idle = slot.readers == 0;
        drop(slot);
        if idle {
            self.relay.ask.send_modify(|ask| {
                ask.width = None;
                ask.fps = 0;
            });
        }
    }
}

/// The capture of the system, plus the display [`BROWSER`].
#[derive(Debug)]
pub(crate) struct WithBrowser {
    system: Arc<dyn Sources>,
    relay: Arc<Relay>,
}

impl WithBrowser {
    pub(crate) fn new(system: Arc<dyn Sources>, relay: Arc<Relay>) -> Self {
        Self { system, relay }
    }
}

impl Sources for WithBrowser {
    /// The lock of the session of the server does not hide the screen of a
    /// browser.
    fn session_locked(&self) -> bool {
        !self.relay.reading() && self.system.session_locked()
    }

    fn screen_access(&self) -> Access {
        self.system.screen_access()
    }

    fn request_screen_access(&self) -> Access {
        self.system.request_screen_access()
    }

    fn microphone_access(&self) -> Access {
        self.system.microphone_access()
    }

    fn request_microphone_access(&self) -> Access {
        self.system.request_microphone_access()
    }

    fn system_audio_access(&self) -> Access {
        self.system.system_audio_access()
    }

    fn request_system_audio_access(&self) -> Access {
        self.system.request_system_audio_access()
    }

    fn displays(&self) -> Result<Vec<Display>, CaptureError> {
        self.system.displays()
    }

    fn outputs(&self) -> Result<Vec<AudioDevice>, CaptureError> {
        self.system.outputs()
    }

    fn inputs(&self) -> Result<Vec<AudioDevice>, CaptureError> {
        self.system.inputs()
    }

    fn start_screen(&self, options: ScreenOptions) -> Result<Box<dyn ScreenFeed>, CaptureError> {
        if options.display.as_deref() == Some(BROWSER) {
            self.relay.feed(&options)
        } else {
            self.system.start_screen(options)
        }
    }

    fn start_audio(&self, source: AudioSource) -> Result<Box<dyn AudioFeed>, CaptureError> {
        self.system.start_audio(source)
    }
}

/// A frame: the width and the height as `u16` little-endian, then RGB8, row
/// after row from the top.
fn image(bytes: &[u8]) -> Result<Image, &'static str> {
    let [w0, w1, h0, h1, rgb @ ..] = bytes else {
        return Err("a frame is shorter than its header");
    };
    let width = u32::from(u16::from_le_bytes([*w0, *w1]));
    let height = u32::from(u16::from_le_bytes([*h0, *h1]));
    if !(1..=MAX_SIDE).contains(&width) || !(1..=MAX_SIDE).contains(&height) {
        return Err("a side of a frame is 0 or above 512 pixels");
    }
    if usize::try_from(width * height * 3).ok() != Some(rgb.len()) {
        return Err("the pixels of a frame do not match its size");
    }
    Ok(Image {
        width,
        height,
        rgb: rgb.to_vec(),
    })
}

pub(crate) async fn upgrade(
    State(dreamview): State<Arc<DreamView>>,
    socket: WebSocketUpgrade,
) -> Response {
    let relay = Arc::clone(&dreamview.browser);
    socket.on_upgrade(move |socket| serve(socket, relay))
}

/// Sends `{ "width", "fps" }` at each change of what the captures read, and
/// takes the frames.
async fn serve(mut socket: WebSocket, relay: Arc<Relay>) {
    let link = relay.link();
    let mut asks = relay.ask.subscribe();
    asks.mark_changed();
    let reason = loop {
        tokio::select! {
            changed = asks.changed() => {
                if changed.is_err() {
                    break None;
                }
                let ask = *asks.borrow_and_update();
                if ask.link != link {
                    break Some("another browser shares its screen");
                }
                let text = json!({ "width": ask.width, "fps": ask.fps }).to_string();
                if socket.send(Message::Text(text.into())).await.is_err() {
                    break None;
                }
            }
            received = socket.recv() => match received {
                Some(Ok(Message::Binary(bytes))) => match image(&bytes) {
                    Ok(image) => relay.push(link, image),
                    Err(reason) => break Some(reason),
                },
                Some(Ok(Message::Close(_)) | Err(_)) | None => break None,
                Some(Ok(_)) => {}
            },
        }
    };
    relay.unlink(link);
    if let Some(reason) = reason {
        let close = CloseFrame {
            code: POLICY,
            reason: reason.into(),
        };
        let _ = socket.send(Message::Close(Some(close))).await;
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;

    fn options(width: u32) -> ScreenOptions {
        ScreenOptions {
            display: Some(BROWSER.to_owned()),
            width,
            fps: 30,
        }
    }

    #[test]
    fn a_frame_must_match_its_header() {
        let mut bytes = vec![2, 0, 1, 0];
        bytes.extend([1, 2, 3, 4, 5, 6]);
        let read = image(&bytes).unwrap();
        assert_eq!((read.width, read.height, read.rgb.len()), (2, 1, 6));
        assert!(image(&bytes[..9]).is_err());
        assert!(image(&[0, 0, 1, 0]).is_err());
        assert!(image(&[1, 2, 1, 0, 0, 0, 0]).is_err());
    }

    #[test]
    fn a_feed_needs_a_link_and_ends_with_it() {
        let relay = Arc::new(Relay::default());
        let refused = relay.feed(&options(160)).err().map(|e| e.kind);
        assert_eq!(refused, Some(FaultKind::NoDevice));

        let link = relay.link();
        let feed = relay.feed(&options(160)).unwrap();
        assert_eq!(relay.ask.borrow().width, Some(160));
        assert!(feed.latest().is_none());
        relay.push(
            link,
            Image {
                width: 1,
                height: 1,
                rgb: vec![9, 9, 9],
            },
        );
        assert_eq!(feed.latest().map(|f| f.seq), Some(1));
        assert!(feed.fault().is_none());

        relay.unlink(link);
        assert_eq!(feed.fault().map(|e| e.kind), Some(FaultKind::Failed));
        drop(feed);
        assert_eq!(relay.ask.borrow().width, None);
    }

    #[test]
    fn a_new_link_replaces_the_one_before() {
        let relay = Arc::new(Relay::default());
        let first = relay.link();
        let feed = relay.feed(&options(160)).unwrap();
        let second = relay.link();
        relay.push(
            first,
            Image {
                width: 1,
                height: 1,
                rgb: vec![1, 1, 1],
            },
        );
        assert!(feed.fault().is_some());
        relay.push(
            second,
            Image {
                width: 1,
                height: 1,
                rgb: vec![2, 2, 2],
            },
        );
        assert_eq!(relay.ask.borrow().link, second);
    }
}
