//! The sound of one source, analysed on a thread of the crate.
//!
//! A source pushes its samples into a [`Ring`]. Every [`HOP`], the thread
//! takes the newest window, analyses it, and replaces [`Analysis`]. A reader
//! takes the newest analysis at its own rate.

mod analysis;
mod beat;
mod device;
mod spectrum;
#[cfg(target_os = "macos")]
mod system;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use self::analysis::{Analyser, Ring};
pub use self::beat::RANGES;
pub use self::device::{inputs, outputs};
pub use self::spectrum::BANDS;
use crate::{CaptureError, Result, lock};

/// The time between two analyses: the history of the beats counts in hops.
const HOP: Duration = Duration::from_millis(10);

/// One sound device.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioDevice {
    /// What [`AudioSource`] takes to name the device.
    pub id: String,
    /// The name that the system shows.
    pub name: String,
    /// Whether the system uses this device by default.
    pub default: bool,
}

/// The sound that [`AudioCapture`] analyses. `None` is the default device.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AudioSource {
    /// What an output plays: the loopback of the output on Windows, the mix
    /// of the system on macOS.
    Output(Option<String>),
    /// A microphone or another input.
    Input(Option<String>),
}

/// One analysis of the newest 2048 samples (about 43 ms at 48 kHz).
#[derive(Debug, Clone, PartialEq)]
pub struct Analysis {
    /// Counts the analyses, one every 10 ms. 0 before the first one.
    pub seq: u64,
    /// The level of each band from 0 to 1, lowest first: 48 bands on a log
    /// scale from 30 Hz to 16 kHz, -70 dB and lower at 0. A slow gain brings
    /// the loudest band of the last seconds to 1.
    pub bands: [f32; BANDS],
    /// The RMS level of the window from 0 to 1, with a slow gain of its own.
    pub level: f32,
    /// Five ranges from 20 Hz to 5 kHz, each from 0 to 1 in steps of 0.1
    /// against its lowest and highest value of the last 200 ms.
    pub ranges: [f32; RANGES],
    /// Counts the beats since the start. Two beats are 100 ms apart at least.
    pub beats: u64,
    /// The energy of the last beat, from 0 to 1 in steps of 0.1. 0 before
    /// the first beat.
    pub energy: f32,
}

impl Default for Analysis {
    fn default() -> Self {
        Self {
            seq: 0,
            bands: [0.0; BANDS],
            level: 0.0,
            ranges: [0.0; RANGES],
            beats: 0,
            energy: 0.0,
        }
    }
}

/// What the source and the analysis thread share with the reader.
#[derive(Debug)]
pub(crate) struct Shared {
    ring: Mutex<Ring>,
    analysis: Mutex<Analysis>,
    fault: Mutex<Option<CaptureError>>,
    stop: AtomicBool,
}

impl Shared {
    /// Add interleaved frames of `channels` samples at `rate` Hz.
    pub(crate) fn push(&self, interleaved: &[f32], channels: usize, rate: u32) {
        lock(&self.ring).push(interleaved, channels, rate);
    }

    /// Record the fault that stopped the source. The first fault stays.
    pub(crate) fn fail(&self, error: CaptureError) {
        lock(&self.fault).get_or_insert(error);
    }
}

/// The capture of one sound source and its analysis. Drop it to stop it.
#[derive(Debug)]
pub struct AudioCapture {
    shared: Arc<Shared>,
    thread: Option<JoinHandle<()>>,
}

impl AudioCapture {
    /// Open `source` and start the analysis.
    ///
    /// # Errors
    ///
    /// - [`ErrorKind::Unsupported`](crate::ErrorKind::Unsupported): Linux has
    ///   no capture of an output.
    /// - [`ErrorKind::Permission`](crate::ErrorKind::Permission): on macOS, the
    ///   permission that the source needs is not given. Request it first.
    /// - [`ErrorKind::NoDevice`](crate::ErrorKind::NoDevice): no device has
    ///   this ID, or the system has no default device.
    /// - [`ErrorKind::Failed`](crate::ErrorKind::Failed): the system did not
    ///   open the device.
    pub fn start(source: AudioSource) -> Result<Self> {
        let shared = Arc::new(Shared {
            ring: Mutex::new(Ring::new()),
            analysis: Mutex::new(Analysis::default()),
            fault: Mutex::new(None),
            stop: AtomicBool::new(false),
        });
        let (ready, opened) = mpsc::sync_channel(1);
        let worker = Arc::clone(&shared);
        // The stream of a source is not `Send` on every platform, so the
        // thread that opens it also owns it.
        let thread = thread::Builder::new()
            .name("govee-capture-audio".to_owned())
            .spawn(move || match device::open(&source, &worker) {
                Ok(stream) => {
                    let _ = ready.send(Ok(()));
                    run(&worker);
                    drop(stream);
                }
                Err(error) => {
                    let _ = ready.send(Err(error));
                }
            })
            .map_err(CaptureError::failed)?;
        match opened.recv() {
            Ok(Ok(())) => Ok(Self {
                shared,
                thread: Some(thread),
            }),
            Ok(Err(error)) => {
                let _ = thread.join();
                Err(error)
            }
            Err(_) => {
                let _ = thread.join();
                Err(CaptureError::failed(
                    "the audio thread stopped before the source opened",
                ))
            }
        }
    }

    /// The newest analysis. It never blocks for longer than one copy.
    #[must_use]
    pub fn latest(&self) -> Analysis {
        lock(&self.shared.analysis).clone()
    }

    /// The fault that stopped the source on its own, if any. The analysis
    /// then shows silence.
    #[must_use]
    pub fn fault(&self) -> Option<CaptureError> {
        lock(&self.shared.fault).clone()
    }
}

impl Drop for AudioCapture {
    fn drop(&mut self) {
        self.shared.stop.store(true, Ordering::Relaxed);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// Analyse the newest window every [`HOP`] until the capture stops.
fn run(shared: &Shared) {
    let mut analyser = Analyser::new();
    let mut window = Box::new([0.0; spectrum::SIZE]);
    let mut last = Instant::now();
    let mut next = last + HOP;
    while !shared.stop.load(Ordering::Relaxed) {
        if let Some(rest) = next.checked_duration_since(Instant::now()) {
            thread::sleep(rest);
        }
        next += HOP;
        let now = Instant::now();
        // A thread that slept too long starts the beat clock again.
        if now > next {
            next = now + HOP;
        }
        let rate = lock(&shared.ring).window(&mut window);
        let analysis = analyser.step(&window, rate, now - last);
        last = now;
        *lock(&shared.analysis) = analysis;
    }
}
