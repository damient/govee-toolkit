//! Synthetic sources for the tests: a gradient screen and a steady beat.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use super::source::{
    Access, Analysis, AudioDevice, AudioFeed, AudioSource, BANDS, CaptureError, Display, FaultKind,
    Frame, Image, ScreenFeed, ScreenOptions, Sources,
};

#[derive(Debug, Default)]
pub(crate) struct Stub {
    /// The fault of the next capture start.
    pub(crate) refuse: Mutex<Option<CaptureError>>,
    pub(crate) starts: AtomicU64,
}

impl Stub {
    pub(crate) fn refusing(kind: FaultKind) -> Self {
        Self {
            refuse: Mutex::new(Some(CaptureError::new(kind, "refused by the stub"))),
            starts: AtomicU64::new(0),
        }
    }

    fn start(&self) -> Result<(), CaptureError> {
        self.starts.fetch_add(1, Ordering::Relaxed);
        let refused = self.refuse.lock().unwrap_or_else(PoisonError::into_inner);
        refused.clone().map_or(Ok(()), Err)
    }
}

/// Red grows from left to right, blue from top to bottom.
pub(crate) fn gradient(width: u32, height: u32) -> Image {
    let mut rgb = Vec::new();
    for y in 0..height {
        for x in 0..width {
            let r = u8::try_from(x * 255 / width.saturating_sub(1).max(1)).unwrap_or(255);
            let b = u8::try_from(y * 255 / height.saturating_sub(1).max(1)).unwrap_or(255);
            rgb.extend_from_slice(&[r, 0, b]);
        }
    }
    Image { width, height, rgb }
}

struct Screen(Arc<Image>, AtomicU64);

impl ScreenFeed for Screen {
    fn latest(&self) -> Option<Frame> {
        Some(Frame {
            seq: self.1.fetch_add(1, Ordering::Relaxed),
            image: Arc::clone(&self.0),
        })
    }

    fn fault(&self) -> Option<CaptureError> {
        None
    }
}

/// One beat per 10 reads.
struct Sound(AtomicU64);

#[allow(clippy::cast_precision_loss)]
pub(crate) fn analysis(seq: u64) -> Analysis {
    let mut bands = [0.0; BANDS];
    for (i, band) in bands.iter_mut().enumerate() {
        *band = 1.0 - (i as f32 / BANDS as f32);
    }
    Analysis {
        seq,
        bands,
        level: 0.5,
        ranges: [0.8, 0.6, 0.4, 0.2, 0.0],
        beats: seq / 10,
        energy: 0.5,
    }
}

impl AudioFeed for Sound {
    fn latest(&self) -> Analysis {
        analysis(self.0.fetch_add(1, Ordering::Relaxed))
    }

    fn fault(&self) -> Option<CaptureError> {
        None
    }
}

impl Sources for Stub {
    fn screen_access(&self) -> Access {
        Access::Granted
    }

    fn request_screen_access(&self) -> Access {
        Access::Granted
    }

    fn microphone_access(&self) -> Access {
        Access::Undetermined
    }

    fn request_microphone_access(&self) -> Access {
        Access::Denied
    }

    fn system_audio_access(&self) -> Access {
        Access::NotRequired
    }

    fn request_system_audio_access(&self) -> Access {
        Access::NotRequired
    }

    fn displays(&self) -> Result<Vec<Display>, CaptureError> {
        Ok(vec![Display {
            id: "1".to_owned(),
            name: "Main".to_owned(),
            width: 1920,
            height: 1080,
            primary: true,
        }])
    }

    fn outputs(&self) -> Result<Vec<AudioDevice>, CaptureError> {
        Ok(vec![AudioDevice {
            id: "out".to_owned(),
            name: "Speakers".to_owned(),
            default: true,
        }])
    }

    fn inputs(&self) -> Result<Vec<AudioDevice>, CaptureError> {
        Err(CaptureError::new(FaultKind::NoDevice, "no microphone"))
    }

    fn start_screen(&self, options: ScreenOptions) -> Result<Box<dyn ScreenFeed>, CaptureError> {
        self.start()?;
        let image = gradient(options.width, options.width * 9 / 16);
        Ok(Box::new(Screen(Arc::new(image), AtomicU64::new(1))))
    }

    fn start_audio(&self, _: AudioSource) -> Result<Box<dyn AudioFeed>, CaptureError> {
        self.start()?;
        Ok(Box::new(Sound(AtomicU64::new(1))))
    }
}
