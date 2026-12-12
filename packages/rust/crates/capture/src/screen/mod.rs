//! A small copy of one display. The newest frame wins: a reader that falls
//! behind skips frames, and nothing queues.

mod downscale;
#[cfg(target_os = "macos")]
pub(crate) mod macos;
#[cfg(windows)]
mod windows;

use std::ops::RangeInclusive;
use std::sync::{Arc, Mutex};

use crate::{CaptureError, Result, lock};

/// The widths that [`ScreenOptions::width`] accepts, in pixels.
const WIDTHS: RangeInclusive<u32> = 64..=512;
/// The rates that [`ScreenOptions::fps`] accepts, in frames per second.
const RATES: RangeInclusive<u32> = 1..=120;

/// One display that the capture can read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Display {
    /// What [`ScreenOptions::display`] takes. It stays the same while the
    /// display stays connected.
    pub id: String,
    /// A name for a list: "Display 1", "Display 2".
    pub name: String,
    /// The width that the system gives the display: pixels on Windows,
    /// points on macOS.
    pub width: u32,
    /// The height, in the unit of [`Self::width`].
    pub height: u32,
    /// Whether the display holds the menu bar or the taskbar.
    pub primary: bool,
}

/// What [`ScreenCapture::start`] captures.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScreenOptions {
    /// The [`Display::id`] to capture. `None` is the primary display.
    pub display: Option<String>,
    /// The width of each [`Image`], from 64 to 512 pixels. The height keeps
    /// the shape of the display.
    pub width: u32,
    /// The most frames per second, from 1 to 120. A display that does not
    /// change gives fewer.
    pub fps: u32,
}

/// A small copy of the display.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Image {
    /// The width, in pixels.
    pub width: u32,
    /// The height, in pixels.
    pub height: u32,
    /// Three bytes per pixel in RGB order, row after row from the top.
    pub rgb: Vec<u8>,
}

/// The newest image of a capture.
#[derive(Debug, Clone)]
pub struct Frame {
    /// Grows by 1 at each change of the display. A frame that only moves the
    /// pointer is no change.
    pub seq: u64,
    /// The image. A clone shares it.
    pub image: Arc<Image>,
}

/// What the capture threads share with the reader.
#[derive(Debug, Default)]
pub(crate) struct Slot {
    frame: Mutex<Option<Frame>>,
    fault: Mutex<Option<CaptureError>>,
}

impl Slot {
    /// Replace the frame with `image`, as the next change of the display.
    pub(crate) fn publish(&self, image: Image) {
        let mut frame = lock(&self.frame);
        let seq = frame.as_ref().map_or(1, |f| f.seq + 1);
        *frame = Some(Frame {
            seq,
            image: Arc::new(image),
        });
    }

    /// Record the fault that stopped the capture. The first fault stays.
    pub(crate) fn fail(&self, error: CaptureError) {
        lock(&self.fault).get_or_insert(error);
    }
}

/// The capture of one display. Drop it to stop it.
#[derive(Debug)]
pub struct ScreenCapture {
    slot: Arc<Slot>,
    _running: Running,
}

#[cfg(target_os = "macos")]
use self::macos::Running;
#[cfg(windows)]
use self::windows::Running;
#[cfg(not(any(windows, target_os = "macos")))]
#[derive(Debug)]
enum Running {}

impl ScreenCapture {
    /// Start the capture of a display.
    ///
    /// # Errors
    ///
    /// - [`ErrorKind::Unsupported`](crate::ErrorKind::Unsupported): Linux has
    ///   no screen capture.
    /// - [`ErrorKind::Permission`](crate::ErrorKind::Permission): on macOS, the
    ///   Screen Recording permission is not given.
    /// - [`ErrorKind::NoDevice`](crate::ErrorKind::NoDevice): no display has
    ///   this ID.
    /// - [`ErrorKind::Failed`](crate::ErrorKind::Failed): `width` or `fps` is
    ///   out of range, or the system did not start the capture.
    // The signature is the one that the server takes.
    #[allow(clippy::needless_pass_by_value)]
    pub fn start(options: ScreenOptions) -> Result<Self> {
        if !WIDTHS.contains(&options.width) {
            return Err(CaptureError::failed(format!(
                "the width must be 64 to 512 pixels, not {}",
                options.width
            )));
        }
        if !RATES.contains(&options.fps) {
            return Err(CaptureError::failed(format!(
                "the rate must be 1 to 120 frames per second, not {}",
                options.fps
            )));
        }
        let slot = Arc::new(Slot::default());
        let running = start(&options, &slot)?;
        Ok(Self {
            slot,
            _running: running,
        })
    }

    /// The newest frame, or `None` before the first one. It never blocks
    /// for longer than one clone of an `Arc`.
    #[must_use]
    pub fn latest(&self) -> Option<Frame> {
        lock(&self.slot.frame).clone()
    }

    /// The fault that stopped the capture on its own, if any. The last frame
    /// then stays.
    #[must_use]
    pub fn fault(&self) -> Option<CaptureError> {
        lock(&self.slot.fault).clone()
    }
}

/// The displays that the capture can read, the primary one first.
///
/// # Errors
///
/// - [`ErrorKind::Unsupported`](crate::ErrorKind::Unsupported): Linux has no
///   screen capture.
/// - [`ErrorKind::Permission`](crate::ErrorKind::Permission): on macOS, the
///   Screen Recording permission is not given.
/// - [`ErrorKind::Failed`](crate::ErrorKind::Failed): the system did not list
///   its displays.
pub fn displays() -> Result<Vec<Display>> {
    let mut found = list()?;
    found.sort_by_key(|display| !display.primary);
    Ok(found)
}

#[cfg(target_os = "macos")]
use self::macos::{list, start};
#[cfg(windows)]
use self::windows::{list, start};

#[cfg(not(any(windows, target_os = "macos")))]
fn list() -> Result<Vec<Display>> {
    Err(unsupported())
}

#[cfg(not(any(windows, target_os = "macos")))]
fn start(_options: &ScreenOptions, _slot: &Arc<Slot>) -> Result<Running> {
    Err(unsupported())
}

#[cfg(not(any(windows, target_os = "macos")))]
fn unsupported() -> CaptureError {
    CaptureError::new(
        crate::ErrorKind::Unsupported,
        "this platform has no screen capture",
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ErrorKind;

    #[test]
    fn each_image_is_the_next_change() {
        let slot = Slot::default();
        let image = || Image {
            width: 1,
            height: 1,
            rgb: vec![1, 2, 3],
        };
        slot.publish(image());
        slot.publish(image());
        let frame = lock(&slot.frame).clone();
        assert_eq!(frame.map(|f| f.seq), Some(2));
    }

    #[test]
    fn a_width_out_of_range_is_an_error() {
        let error = ScreenCapture::start(ScreenOptions {
            display: None,
            width: 32,
            fps: 30,
        })
        .err();
        assert_eq!(error.map(|e| e.kind), Some(ErrorKind::Failed));
    }
}
