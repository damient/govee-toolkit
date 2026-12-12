//! The clock of the player: the position of the audio output. Without an
//! output, or with the audio off, a silent clock keeps the same time.

use std::fmt;
#[cfg(feature = "audio")]
use std::sync::Arc;
use std::time::Instant;

pub(crate) trait Clock: Send + fmt::Debug {
    /// Answers the fault of the audio output, if any. The clock then goes on.
    fn play(&mut self) -> Option<String>;
    fn pause(&mut self);
    fn seek(&mut self, t: f64);
    /// Seconds.
    fn position(&self) -> f64;
    /// Seconds.
    fn duration(&self) -> f64;
    /// The time goes on.
    fn set_audio(&mut self, on: bool);
}

/// Interleaved samples.
#[cfg(feature = "audio")]
#[derive(Debug, Clone)]
pub(crate) struct Pcm {
    pub(crate) channels: u16,
    pub(crate) rate: u32,
    pub(crate) samples: Arc<[f32]>,
}

#[cfg(feature = "audio")]
impl Pcm {
    pub(crate) fn duration(&self) -> f64 {
        let frames = self.samples.len() / usize::from(self.channels.max(1));
        #[allow(clippy::cast_precision_loss)]
        let seconds = frames as f64 / f64::from(self.rate.max(1));
        seconds
    }
}

#[derive(Debug, Clone)]
pub(crate) struct Silent {
    base: f64,
    started: Option<Instant>,
    duration: f64,
}

impl Silent {
    pub(crate) fn new(duration: f64) -> Self {
        Self {
            base: 0.0,
            started: None,
            duration,
        }
    }
}

impl Clock for Silent {
    fn play(&mut self) -> Option<String> {
        self.started.get_or_insert_with(Instant::now);
        None
    }

    fn pause(&mut self) {
        self.base = self.position();
        self.started = None;
    }

    fn seek(&mut self, t: f64) {
        self.base = t;
        if self.started.is_some() {
            self.started = Some(Instant::now());
        }
    }

    fn position(&self) -> f64 {
        let run = self.started.map_or(0.0, |at| at.elapsed().as_secs_f64());
        (self.base + run).min(self.duration)
    }

    fn duration(&self) -> f64 {
        self.duration
    }

    fn set_audio(&mut self, _: bool) {}
}

#[cfg(feature = "audio")]
#[derive(Debug)]
pub(crate) struct Track {
    pcm: Pcm,
    silent: Silent,
    speaker: Option<super::speaker::Speaker>,
    audio: bool,
    /// The output of the room, or `None` for the default output.
    device: Option<String>,
}

#[cfg(feature = "audio")]
impl Track {
    pub(crate) fn new(pcm: Pcm, device: Option<String>) -> Self {
        Self {
            silent: Silent::new(pcm.duration()),
            pcm,
            speaker: None,
            audio: true,
            device,
        }
    }
}

#[cfg(feature = "audio")]
impl Clock for Track {
    fn play(&mut self) -> Option<String> {
        if self.speaker.is_none() {
            match super::speaker::Speaker::open(
                &self.pcm,
                self.silent.position(),
                self.device.as_deref(),
            ) {
                Ok(speaker) => self.speaker = Some(speaker),
                Err(error) => {
                    self.silent.play();
                    return Some(format!("the audio does not play: {error}"));
                }
            }
        }
        if let Some(speaker) = &self.speaker {
            speaker.set_volume(self.audio);
            speaker.play();
        }
        None
    }

    fn pause(&mut self) {
        if let Some(speaker) = &self.speaker {
            speaker.pause();
            self.silent.seek(speaker.position());
        }
        self.silent.pause();
    }

    fn seek(&mut self, t: f64) {
        if let Some(speaker) = &self.speaker {
            speaker.seek(t);
        }
        self.silent.seek(t);
    }

    fn position(&self) -> f64 {
        if let Some(speaker) = &self.speaker {
            // At the end, the player gives a position some milliseconds short
            // of the duration (167.495 s for 167.497 s, seen on macOS). The
            // playback would never end.
            if speaker.finished() {
                return self.pcm.duration();
            }
            return speaker.position().min(self.pcm.duration());
        }
        self.silent.position()
    }

    fn duration(&self) -> f64 {
        self.pcm.duration()
    }

    fn set_audio(&mut self, on: bool) {
        self.audio = on;
        if let Some(speaker) = &self.speaker {
            speaker.set_volume(on);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_silent_clock_holds_on_pause_and_moves_on_seek() {
        let mut clock = Silent::new(10.0);
        assert!(clock.position().abs() < f64::EPSILON);
        clock.seek(4.0);
        assert!((clock.position() - 4.0).abs() < f64::EPSILON);
        clock.play();
        clock.pause();
        let held = clock.position();
        assert!((4.0..4.1).contains(&held));
        clock.seek(11.0);
        assert!((clock.position() - 10.0).abs() < f64::EPSILON);
    }

    #[cfg(feature = "audio")]
    #[test]
    fn the_duration_comes_from_the_samples() {
        let pcm = Pcm {
            channels: 2,
            rate: 4,
            samples: Arc::from(vec![0.0; 16]),
        };
        assert!((pcm.duration() - 2.0).abs() < f64::EPSILON);
    }
}
