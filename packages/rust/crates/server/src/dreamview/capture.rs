//! [`Sources`] over the `govee-capture` crate.

use std::sync::{Arc, Mutex, PoisonError};

use govee_capture as cap;

use super::source::{
    Access, Analysis, AudioDevice, AudioFeed, AudioSource, CaptureError, Display, FaultKind, Frame,
    Image, ScreenFeed, ScreenOptions, Sources,
};

#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct System;

fn access(access: cap::Access) -> Access {
    match access {
        cap::Access::Granted => Access::Granted,
        cap::Access::Denied => Access::Denied,
        cap::Access::Undetermined => Access::Undetermined,
        cap::Access::NotRequired => Access::NotRequired,
    }
}

fn fault(error: cap::CaptureError) -> CaptureError {
    let kind = match error.kind {
        cap::ErrorKind::Unsupported => FaultKind::Unsupported,
        cap::ErrorKind::Permission => FaultKind::Permission,
        cap::ErrorKind::NoDevice => FaultKind::NoDevice,
        cap::ErrorKind::Failed => FaultKind::Failed,
    };
    CaptureError::new(kind, error.message)
}

fn device(device: cap::AudioDevice) -> AudioDevice {
    AudioDevice {
        id: device.id,
        name: device.name,
        default: device.default,
    }
}

/// The capture handles are `Send`. The mutex makes the feed `Sync`, and it
/// keeps the last copy so that an image is copied once per change.
struct Screen(Mutex<(cap::ScreenCapture, Option<Frame>)>);

impl ScreenFeed for Screen {
    fn latest(&self) -> Option<Frame> {
        let mut guard = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let (capture, last) = &mut *guard;
        let frame = capture.latest()?;
        if last.as_ref().is_none_or(|kept| kept.seq != frame.seq) {
            *last = Some(Frame {
                seq: frame.seq,
                image: Arc::new(Image {
                    width: frame.image.width,
                    height: frame.image.height,
                    rgb: frame.image.rgb.clone(),
                }),
            });
        }
        last.clone()
    }

    fn fault(&self) -> Option<CaptureError> {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .0
            .fault()
            .map(fault)
    }
}

struct Audio(Mutex<cap::AudioCapture>);

impl AudioFeed for Audio {
    fn latest(&self) -> Analysis {
        let analysis = self
            .0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .latest();
        Analysis {
            seq: analysis.seq,
            bands: analysis.bands,
            level: analysis.level,
            ranges: analysis.ranges,
            beats: analysis.beats,
            energy: analysis.energy,
        }
    }

    fn fault(&self) -> Option<CaptureError> {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .fault()
            .map(fault)
    }
}

impl Sources for System {
    fn session_locked(&self) -> bool {
        cap::session_locked()
    }

    fn screen_access(&self) -> Access {
        access(cap::screen_access())
    }

    fn request_screen_access(&self) -> Access {
        access(cap::request_screen_access())
    }

    fn microphone_access(&self) -> Access {
        access(cap::microphone_access())
    }

    fn request_microphone_access(&self) -> Access {
        access(cap::request_microphone_access())
    }

    fn system_audio_access(&self) -> Access {
        access(cap::system_audio_access())
    }

    fn request_system_audio_access(&self) -> Access {
        access(cap::request_system_audio_access())
    }

    fn displays(&self) -> Result<Vec<Display>, CaptureError> {
        let displays = cap::displays().map_err(fault)?;
        Ok(displays
            .into_iter()
            .map(|display| Display {
                id: display.id,
                name: display.name,
                width: display.width,
                height: display.height,
                primary: display.primary,
            })
            .collect())
    }

    fn outputs(&self) -> Result<Vec<AudioDevice>, CaptureError> {
        Ok(cap::outputs()
            .map_err(fault)?
            .into_iter()
            .map(device)
            .collect())
    }

    fn inputs(&self) -> Result<Vec<AudioDevice>, CaptureError> {
        Ok(cap::inputs()
            .map_err(fault)?
            .into_iter()
            .map(device)
            .collect())
    }

    fn start_screen(&self, options: ScreenOptions) -> Result<Box<dyn ScreenFeed>, CaptureError> {
        let capture = cap::ScreenCapture::start(cap::ScreenOptions {
            display: options.display,
            width: options.width,
            fps: options.fps,
        })
        .map_err(fault)?;
        Ok(Box::new(Screen(Mutex::new((capture, None)))))
    }

    fn start_audio(&self, source: AudioSource) -> Result<Box<dyn AudioFeed>, CaptureError> {
        let source = match source {
            AudioSource::Output(id) => cap::AudioSource::Output(id),
            AudioSource::Input(id) => cap::AudioSource::Input(id),
        };
        let capture = cap::AudioCapture::start(source).map_err(fault)?;
        Ok(Box::new(Audio(Mutex::new(capture))))
    }
}
