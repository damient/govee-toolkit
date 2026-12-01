//! The audio output of this computer: the player and the mixer of rodio,
//! over an output stream of cpal.

use std::num::NonZero;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, mpsc};
use std::time::Duration;

use rodio::cpal::traits::{HostTrait, StreamTrait};
use rodio::cpal::{BufferSize, SampleFormat, Stream, SupportedBufferSize};
use rodio::mixer::Mixer;
use rodio::source::SeekError;
use rodio::{ChannelCount, DeviceTrait, Player, SampleRate, Source};

use super::audio::Pcm;

/// The output stream of cpal cannot move to another thread, so a thread of
/// its own holds it until the speaker drops.
pub(crate) struct Speaker {
    player: Arc<Player>,
    /// Nanoseconds from the write of a sample to its playback, as the OS
    /// reports it in each callback. A Bluetooth output adds about 200 ms.
    delay: Arc<AtomicU64>,
    /// The bits of the `f64` position at the last `play` or `seek`. The
    /// samples of that position sound only after `delay`.
    floor: AtomicU64,
    /// The track at its start. The player drops a source at its end, so a
    /// seek after the end appends this copy first.
    source: Samples,
    /// Dropping it ends the thread that holds the output stream.
    _keep: mpsc::Sender<()>,
}

impl std::fmt::Debug for Speaker {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Speaker").finish_non_exhaustive()
    }
}

/// The decoded track, shared with the player without a copy.
///
/// `rodio::buffer::SamplesBuffer` is not used: its `try_seek` subtracts the
/// channel of the next sample from the new position, so a seek to 0 between
/// the two samples of a stereo frame overflows. A stop seeks to 0.
#[derive(Clone)]
struct Samples {
    data: Arc<[f32]>,
    pos: usize,
    channels: ChannelCount,
    rate: SampleRate,
}

impl Iterator for Samples {
    type Item = f32;

    fn next(&mut self) -> Option<f32> {
        let sample = self.data.get(self.pos).copied()?;
        self.pos += 1;
        Some(sample)
    }
}

impl Source for Samples {
    fn current_span_len(&self) -> Option<usize> {
        Some(self.data.len().saturating_sub(self.pos))
    }

    fn channels(&self) -> ChannelCount {
        self.channels
    }

    fn sample_rate(&self) -> SampleRate {
        self.rate
    }

    fn total_duration(&self) -> Option<Duration> {
        let frames = self.data.len() / usize::from(self.channels.get());
        #[allow(clippy::cast_precision_loss)]
        Some(Duration::from_secs_f64(
            frames as f64 / f64::from(self.rate.get()),
        ))
    }

    /// Keeps the channel of the next sample, so that left stays left.
    fn try_seek(&mut self, pos: Duration) -> Result<(), SeekError> {
        let channels = usize::from(self.channels.get());
        let frames = self.data.len() / channels;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let frame = ((pos.as_secs_f64() * f64::from(self.rate.get())) as usize).min(frames);
        self.pos = (frame * channels + self.pos % channels).min(self.data.len());
        Ok(())
    }
}

/// Opens the default output with a buffer of about 50 ms, inside the range of
/// the device. rodio asks 50 ms rounded up to a power of two (2048 frames at
/// 48 kHz). A Bluetooth output refuses it: its range stops at 960 frames.
///
/// The stream is built here and not through rodio: only the callback of cpal
/// carries the delay to playback. Each callback stores it in `delay`.
fn open_output(delay: Arc<AtomicU64>) -> Result<(Stream, Mixer), String> {
    let device = rodio::cpal::default_host()
        .default_output_device()
        .ok_or("this computer has no audio output")?;
    let supported = device.default_output_config().map_err(|e| chain(&e))?;
    if supported.sample_format() != SampleFormat::F32 {
        return Err(format!(
            "the audio output takes {} samples, and the player sends f32",
            supported.sample_format()
        ));
    }
    let mut config = supported.config();
    let mut frames = config.sample_rate / 20;
    if let SupportedBufferSize::Range { min, max } = *supported.buffer_size() {
        frames = frames.clamp(min, max.max(min));
    }
    config.buffer_size = BufferSize::Fixed(frames);
    let channels = NonZero::new(config.channels).ok_or("the audio output has no channel")?;
    let rate = NonZero::new(config.sample_rate).ok_or("the audio output has no sample rate")?;
    let (mixer, mut source) = rodio::mixer::mixer(channels, rate);
    let stream = device
        .build_output_stream::<f32, _, _>(
            config,
            move |data, info| {
                let stamp = info.timestamp();
                let ahead = stamp.playback.duration_since(stamp.callback);
                delay.store(
                    u64::try_from(ahead.as_nanos()).unwrap_or(u64::MAX),
                    Ordering::Relaxed,
                );
                for sample in data.iter_mut() {
                    *sample = source.next().unwrap_or(0.0);
                }
            },
            |_| {},
            None,
        )
        .map_err(|e| chain(&e))?;
    stream.play().map_err(|e| chain(&e))?;
    Ok((stream, mixer))
}

/// The message of `error` and of each source. rodio puts the cause, the
/// answer of the OS, in a source.
fn chain(error: &dyn std::error::Error) -> String {
    let mut text = error.to_string();
    let mut source = error.source();
    while let Some(cause) = source {
        text.push_str(": ");
        text.push_str(&cause.to_string());
        source = cause.source();
    }
    text
}

impl Speaker {
    /// Opens the default output, paused at `at` seconds.
    pub(crate) fn open(pcm: &Pcm, at: f64) -> Result<Self, String> {
        let channels = NonZero::new(pcm.channels).ok_or("the audio has no channel")?;
        let rate = NonZero::new(pcm.rate).ok_or("the audio has no sample rate")?;
        let source = Samples {
            data: Arc::clone(&pcm.samples),
            pos: 0,
            channels,
            rate,
        };
        let kept = source.clone();
        let (ready, answer) = mpsc::channel();
        let (keep, hold) = mpsc::channel::<()>();
        let delay = Arc::new(AtomicU64::new(0));
        let stored = Arc::clone(&delay);
        std::thread::Builder::new()
            .name("govee-audio".to_owned())
            .spawn(move || {
                let (stream, mixer) = match open_output(stored) {
                    Ok(output) => output,
                    Err(error) => {
                        let _ = ready.send(Err(error));
                        return;
                    }
                };
                let player = Arc::new(Player::connect_new(&mixer));
                player.pause();
                player.append(source);
                let _ = ready.send(Ok(player));
                // Returns when the speaker drops its sender.
                let _ = hold.recv();
                drop(stream);
            })
            .map_err(|e| e.to_string())?;
        let player = answer.recv().map_err(|e| e.to_string())??;
        let speaker = Self {
            player,
            delay,
            floor: AtomicU64::new(0),
            source: kept,
            _keep: keep,
        };
        speaker.seek(at);
        Ok(speaker)
    }

    pub(crate) fn play(&self) {
        self.mark();
        self.player.play();
    }

    pub(crate) fn pause(&self) {
        self.player.pause();
    }

    pub(crate) fn seek(&self, t: f64) {
        // An empty player takes the seek but keeps the position of the end.
        if self.player.empty() {
            self.player.append(self.source.clone());
        }
        let _ = self.player.try_seek(Duration::from_secs_f64(t.max(0.0)));
        self.mark();
    }

    fn mark(&self) {
        let at = self.player.get_pos().as_secs_f64();
        self.floor.store(at.to_bits(), Ordering::Relaxed);
    }

    /// The position that sounds now: the position of the player less the
    /// delay to playback. Paused, the tail of the output plays out, so the
    /// position of the player sounds.
    pub(crate) fn position(&self) -> f64 {
        let at = self.player.get_pos().as_secs_f64();
        if self.player.is_paused() {
            return at;
        }
        #[allow(clippy::cast_precision_loss)]
        let delay = self.delay.load(Ordering::Relaxed) as f64 / 1e9;
        (at - delay).max(f64::from_bits(self.floor.load(Ordering::Relaxed)))
    }

    pub(crate) fn set_volume(&self, on: bool) {
        self.player.set_volume(if on { 1.0 } else { 0.0 });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stereo() -> Samples {
        Samples {
            data: Arc::from(vec![0.0_f32; 8]),
            pos: 0,
            channels: ChannelCount::new(2).unwrap_or(ChannelCount::MIN),
            rate: SampleRate::new(2).unwrap_or(SampleRate::MIN),
        }
    }

    #[test]
    fn a_seek_to_zero_between_two_channels_keeps_the_channel() {
        let mut source = stereo();
        source.next();
        assert!(source.try_seek(Duration::ZERO).is_ok());
        assert_eq!(source.pos, 1);
    }

    #[test]
    fn a_seek_past_the_end_stops_at_the_end() {
        let mut source = stereo();
        assert!(source.try_seek(Duration::from_secs(9)).is_ok());
        assert_eq!(source.pos, 8);
    }
}
