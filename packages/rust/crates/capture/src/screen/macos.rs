//! The screen on macOS, through `ScreenCaptureKit` (macOS 12.3 and later).
//! The framework scales the display to the width asked for, and hands only
//! the frames in which the display changed.
#![allow(unsafe_code)]

use std::sync::Arc;

use screencapturekit::cm::SCFrameStatus;
use screencapturekit::cv::CVPixelBufferLockFlags;
use screencapturekit::error::SCStreamErrorCode;
use screencapturekit::prelude::{
    CMSampleBuffer, CMSampleBufferExt, CMSampleBufferSCExt, CMTime, PixelFormat, SCContentFilter,
    SCDisplay, SCError, SCShareableContent, SCStream, SCStreamConfiguration, SCStreamDelegateTrait,
    SCStreamOutputTrait, SCStreamOutputType,
};

use super::{Display, ScreenOptions, Slot, downscale};
use crate::{Access, CaptureError, ErrorKind, Result, screen_access};

/// The frames that the framework keeps ready. A deeper queue adds latency.
const QUEUE: u32 = 3;

/// The running stream. Drop stops it.
#[derive(Debug)]
pub(crate) struct Running(Stream);

struct Stream(SCStream);

impl std::fmt::Debug for Stream {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("SCStream")
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.0.stop_capture();
    }
}

pub(super) fn list() -> Result<Vec<Display>> {
    Ok(shareable()?
        .iter()
        .enumerate()
        .map(|(index, display)| describe(index, display))
        .collect())
}

pub(super) fn start(options: &ScreenOptions, slot: &Arc<Slot>) -> Result<Running> {
    let displays = shareable()?;
    let display = match &options.display {
        Some(id) => displays.iter().find(|d| d.display_id().to_string() == *id),
        None => displays
            .iter()
            .enumerate()
            .find(|(index, d)| describe(*index, d).primary)
            .map(|(_, d)| d)
            .or_else(|| displays.first()),
    }
    .ok_or_else(|| {
        let id = options.display.as_deref().unwrap_or("primary");
        CaptureError::new(ErrorKind::NoDevice, format!("no display has the ID {id}"))
    })?;
    let filter = SCContentFilter::create()
        .with_display(display)
        .with_excluding_windows(&[])
        .build()
        .map_err(convert)?;
    let width = options.width;
    let height =
        (u64::from(width) * u64::from(display.height()) / u64::from(display.width().max(1))).max(1);
    let config = SCStreamConfiguration::new()
        .with_width(width)
        .with_height(u32::try_from(height).unwrap_or(width))
        .with_pixel_format(PixelFormat::BGRA)
        .with_shows_cursor(false)
        .with_queue_depth(QUEUE)
        .with_minimum_frame_interval(&CMTime::from_seconds(1.0 / f64::from(options.fps), 600));
    let mut stream =
        SCStream::new_with_delegate(&filter, &config, Watch(Arc::clone(slot))).map_err(convert)?;
    stream
        .add_output_handler(
            Frames {
                slot: Arc::clone(slot),
                width,
            },
            SCStreamOutputType::Screen,
        )
        .map_err(convert)?;
    stream.start_capture().map_err(convert)?;
    Ok(Running(Stream(stream)))
}

/// The displays, after a check of the permission: without it, the framework
/// waits for a prompt that a process without a window never shows.
fn shareable() -> Result<Vec<SCDisplay>> {
    if screen_access() != Access::Granted {
        return Err(CaptureError::new(
            ErrorKind::Permission,
            "the Screen Recording permission is not given",
        ));
    }
    Ok(SCShareableContent::get().map_err(convert)?.displays())
}

fn describe(index: usize, display: &SCDisplay) -> Display {
    let frame = display.frame();
    Display {
        id: display.display_id().to_string(),
        name: format!("Display {}", index + 1),
        width: display.width(),
        height: display.height(),
        // The main display holds the origin of the global coordinates.
        primary: frame.origin.x == 0.0 && frame.origin.y == 0.0,
    }
}

/// A fault of the framework, as a [`CaptureError`].
// By value, so that `map_err(convert)` reads.
#[allow(clippy::needless_pass_by_value)]
pub(crate) fn convert(error: SCError) -> CaptureError {
    let kind = match &error {
        SCError::PermissionDenied(_)
        | SCError::SCStreamError {
            code: SCStreamErrorCode::UserDeclined,
            ..
        } => ErrorKind::Permission,
        SCError::DisplayNotFound(_) | SCError::NoShareableContent(_) => ErrorKind::NoDevice,
        _ => ErrorKind::Failed,
    };
    CaptureError::new(kind, error.to_string())
}

struct Watch(Arc<Slot>);

impl SCStreamDelegateTrait for Watch {
    fn did_stop_with_error(&self, error: SCError) {
        self.0.fail(convert(error));
    }
}

struct Frames {
    slot: Arc<Slot>,
    width: u32,
}

impl SCStreamOutputTrait for Frames {
    fn did_output_sample_buffer(&self, sample: CMSampleBuffer, of_type: SCStreamOutputType) {
        if of_type != SCStreamOutputType::Screen {
            return;
        }
        // An idle frame repeats the one before: the display did not change.
        if !matches!(
            sample.frame_status(),
            Some(SCFrameStatus::Complete | SCFrameStatus::Started)
        ) {
            return;
        }
        let Some(buffer) = sample.pixel_buffer() else {
            return;
        };
        let Ok(pixels) = buffer.lock(CVPixelBufferLockFlags::READ_ONLY) else {
            return;
        };
        // SAFETY: the guard keeps the buffer locked, and the slice borrows
        // the guard. The stream asks for BGRA, which has one plane.
        let Some(bgra) = (unsafe { pixels.as_slice() }) else {
            return;
        };
        if let Some(image) = downscale::shrink(
            bgra,
            pixels.width(),
            pixels.height(),
            pixels.bytes_per_row(),
            self.width,
        ) {
            self.slot.publish(image);
        }
    }
}
