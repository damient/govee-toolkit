//! The audio output of this computer, through rodio.

use std::num::NonZero;
use std::sync::{Arc, mpsc};
use std::time::Duration;

use rodio::buffer::SamplesBuffer;
use rodio::{DeviceSinkBuilder, Player};

use super::audio::Pcm;

/// The output stream of cpal cannot move to another thread, so a thread of
/// its own holds it until the speaker drops.
pub(crate) struct Speaker {
    player: Arc<Player>,
    /// Dropping it ends the thread that holds the output stream.
    _keep: mpsc::Sender<()>,
}

impl std::fmt::Debug for Speaker {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Speaker").finish_non_exhaustive()
    }
}

impl Speaker {
    /// Opens the default output, paused at `at` seconds.
    pub(crate) fn open(pcm: &Pcm, at: f64) -> Result<Self, String> {
        let channels = NonZero::new(pcm.channels).ok_or("the audio has no channel")?;
        let rate = NonZero::new(pcm.rate).ok_or("the audio has no sample rate")?;
        let samples = Arc::clone(&pcm.samples);
        let (ready, answer) = mpsc::channel();
        let (keep, hold) = mpsc::channel::<()>();
        std::thread::Builder::new()
            .name("govee-audio".to_owned())
            .spawn(move || {
                let mut sink = match DeviceSinkBuilder::open_default_sink() {
                    Ok(sink) => sink,
                    Err(error) => {
                        let _ = ready.send(Err(error.to_string()));
                        return;
                    }
                };
                sink.log_on_drop(false);
                let player = Arc::new(Player::connect_new(sink.mixer()));
                player.pause();
                player.append(SamplesBuffer::new(channels, rate, samples.to_vec()));
                let _ = ready.send(Ok(player));
                // Returns when the speaker drops its sender.
                let _ = hold.recv();
                drop(sink);
            })
            .map_err(|e| e.to_string())?;
        let player = answer.recv().map_err(|e| e.to_string())??;
        let speaker = Self {
            player,
            _keep: keep,
        };
        speaker.seek(at);
        Ok(speaker)
    }

    pub(crate) fn play(&self) {
        self.player.play();
    }

    pub(crate) fn pause(&self) {
        self.player.pause();
    }

    pub(crate) fn seek(&self, t: f64) {
        let _ = self.player.try_seek(Duration::from_secs_f64(t.max(0.0)));
    }

    pub(crate) fn position(&self) -> f64 {
        self.player.get_pos().as_secs_f64()
    }

    pub(crate) fn set_volume(&self, on: bool) {
        self.player.set_volume(if on { 1.0 } else { 0.0 });
    }
}
