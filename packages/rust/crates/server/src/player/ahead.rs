//! Frames rendered `bulbs.lead` seconds ahead of the clock. A bulb fades on its
//! own and takes the newest frame. A stream takes the frame of the clock.

use std::collections::VecDeque;

use crate::stage::Output;

/// A paused clock keeps one frame. This bounds a running clock.
const MOST: usize = 600;

#[derive(Debug, Default)]
pub(crate) struct Ahead {
    frames: VecDeque<Output>,
}

impl Ahead {
    pub(crate) fn clear(&mut self) {
        self.frames.clear();
    }

    /// `output.t` must be at or after the frames kept.
    pub(crate) fn push(&mut self, output: &Output) {
        let mut spare = None;
        if self
            .frames
            .back()
            .is_some_and(|last| output.t <= last.t + 1e-6)
        {
            spare = self.frames.pop_back();
        }
        if self.frames.len() >= MOST {
            spare = self.frames.pop_front();
        }
        let mut frame = spare.unwrap_or_default();
        frame.copy_from(output);
        self.frames.push_back(frame);
    }

    /// The frame of `t` and the newest. After a seek back, both are the oldest.
    pub(crate) fn at(&mut self, t: f64) -> Option<(&Output, &Output)> {
        while self.frames.get(1).is_some_and(|next| next.t <= t + 1e-6) {
            self.frames.pop_front();
        }
        Some((self.frames.front()?, self.frames.back()?))
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    fn frame(t: f64) -> Output {
        let mut output = Output::default();
        output.t = t;
        output
    }

    #[test]
    fn a_stream_takes_the_frame_of_the_clock_and_a_bulb_the_newest() {
        let mut ahead = Ahead::default();
        for k in 0..10 {
            ahead.push(&frame(f64::from(k) * 0.1));
        }
        let (now, newest) = ahead.at(0.55).unwrap();
        assert!((now.t - 0.5).abs() < 1e-9);
        assert!((newest.t - 0.9).abs() < 1e-9);
    }

    #[test]
    fn a_paused_clock_keeps_one_frame_of_its_time() {
        let mut ahead = Ahead::default();
        for _ in 0..50 {
            ahead.push(&frame(2.0));
        }
        assert_eq!(ahead.frames.len(), 1);
    }

    #[test]
    fn before_the_clock_reaches_a_frame_both_take_the_oldest() {
        let mut ahead = Ahead::default();
        ahead.push(&frame(1.0));
        ahead.push(&frame(1.1));
        let (now, newest) = ahead.at(0.9).unwrap();
        assert!((now.t - 1.0).abs() < 1e-9);
        assert!((newest.t - 1.1).abs() < 1e-9);
    }
}
