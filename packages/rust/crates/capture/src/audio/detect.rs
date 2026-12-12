// Adapted from govee-mirror by Replica- (https://github.com/Replica-/govee-mirror),
// `apps/mirror/src/sound/detect.rs`, under the MIT License:
//
// MIT License
//
// Copyright (c) 2026 Damien Thery
//
// Permission is hereby granted, free of charge, to any person obtaining a copy
// of this software and associated documentation files (the "Software"), to deal
// in the Software without restriction, including without limitation the rights
// to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
// copies of the Software, and to permit persons to whom the Software is
// furnished to do so, subject to the following conditions:
//
// The above copyright notice and this permission notice shall be included in
// all copies or substantial portions of the Software.
//
// THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
// IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
// FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
// AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
// LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
// OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
// SOFTWARE.

//! When the bass counts as a beat: a jump above the average of the last
//! second or so. The average follows the loudness of the song and the volume.

/// How fast the average follows the level, per analysis: about one second at
/// one analysis every 20 ms.
const FOLLOW: f32 = 0.02;
/// The lowest level that a beat must reach, so that quiet noise does not
/// count. On the 0 to 1 scale of the spectrum, before the gain.
const FLOOR: f32 = 0.25;
/// How far above the average a beat must jump, on the 0 to 1 scale of the
/// spectrum: 0.085 is about 6 dB.
const MARGIN: f32 = 0.085;

/// Follows the bass level from one analysis to the next.
#[derive(Debug, Default)]
pub(crate) struct Detector {
    average: f32,
    /// A beat needs the level to fall below the trigger after the one before,
    /// so that one long note is one beat.
    armed: bool,
}

impl Detector {
    /// Whether `level` is a beat.
    pub(crate) fn step(&mut self, level: f32) -> bool {
        let trigger = (self.average + MARGIN).max(FLOOR);
        let beat = self.armed && level >= trigger;
        if beat {
            self.armed = false;
        } else if level < trigger {
            self.armed = true;
        }
        self.average += (level - self.average) * FOLLOW;
        beat
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(detector: &mut Detector, levels: &[f32]) -> usize {
        levels.iter().filter(|&&level| detector.step(level)).count()
    }

    #[test]
    fn a_kick_over_a_steady_bass_is_one_beat_and_a_held_note_is_one_beat() {
        let mut detector = Detector::default();
        // Six seconds of steady bass set the average.
        assert_eq!(run(&mut detector, &[0.5; 300]), 0);
        assert_eq!(run(&mut detector, &[0.7, 0.7, 0.7, 0.5, 0.5]), 1);
        assert_eq!(run(&mut detector, &[0.5, 0.7]), 1);
    }

    #[test]
    fn the_trigger_follows_a_louder_song() {
        let mut detector = Detector::default();
        run(&mut detector, &[0.8; 300]);
        // A level that was a beat in a quiet song is no beat now.
        assert_eq!(run(&mut detector, &[0.82]), 0);
    }

    #[test]
    fn silence_and_quiet_noise_are_no_beat() {
        let mut detector = Detector::default();
        assert_eq!(run(&mut detector, &[0.0, 0.1, 0.0, 0.2, 0.0]), 0);
    }
}
