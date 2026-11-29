//! The palette of a layer at one time, as the `palette(x)` of a script reads
//! it.

use super::color::{Gradient, Rgb, mix};
use super::records::PaletteState;

/// The palette at one time: the current gradient, and the previous one while
/// it fades out.
#[derive(Debug, Clone, PartialEq)]
pub struct Palette {
    current: Gradient,
    previous: Gradient,
    mix: f32,
}

impl Default for Palette {
    fn default() -> Self {
        Self {
            current: Gradient::new(&[]),
            previous: Gradient::new(&[]),
            mix: 1.0,
        }
    }
}

impl Palette {
    /// A palette of one gradient.
    #[must_use]
    pub fn new(stops: &[Rgb]) -> Self {
        Self {
            current: Gradient::new(stops),
            previous: Gradient::new(&[]),
            mix: 1.0,
        }
    }

    /// Follows a new state. A gradient is built again only when its stops
    /// change.
    pub fn update(&mut self, state: &PaletteState) {
        if self.current.stops() != state.current.as_slice() {
            self.current = Gradient::new(&state.current);
        }
        if self.previous.stops() != state.previous.as_slice() {
            self.previous = Gradient::new(&state.previous);
        }
        self.mix = state.mix;
    }

    /// The color at `x`. The palette repeats each unit.
    #[must_use]
    pub fn sample(&self, x: f32) -> Rgb {
        let c = self.current.sample(x);
        if self.mix >= 1.0 {
            c
        } else {
            mix(self.previous.sample(x), c, self.mix)
        }
    }
}
