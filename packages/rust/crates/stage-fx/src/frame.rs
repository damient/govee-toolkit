//! The frame state, as the effect reads it.

use crate::abi::{Bands, FrameState, Grid, PaletteState};
use crate::color::{Gradient, Rgb, mix};
use crate::manifest::Band;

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

/// What an effect receives for each frame.
#[derive(Debug, Clone, Copy)]
pub struct Frame<'a> {
    /// The time of the music, in seconds.
    pub t: f64,
    /// The time since the previous frame, in seconds: 0.001 to 0.25.
    pub dt: f64,
    /// The mean time between two beats, in seconds.
    pub period: f32,
    /// The tempo, in beats per minute.
    pub tempo: f32,
    /// The bands at `t`, 0 to 1.
    pub bands: Bands,
    /// The beat grid at `t`.
    pub beat: Grid,
    /// The bar grid at `t`.
    pub bar: Grid,
    /// The chroma of the current beat, 12 values 0 to 1, C first.
    pub chroma: [f32; 12],
    /// The spectrum at `t`, 0 to 1 per band.
    pub spectrum: &'a [f32],
    /// The palette of the layer at `t`.
    pub palette: &'a Palette,
}

impl<'a> Frame<'a> {
    /// The frame view of a decoded state.
    #[must_use]
    pub fn new(state: &'a FrameState, palette: &'a Palette) -> Self {
        Self {
            t: state.t,
            dt: state.dt,
            period: state.period,
            tempo: state.tempo,
            bands: state.bands,
            beat: state.beat,
            bar: state.bar,
            chroma: state.chroma,
            spectrum: &state.spectrum,
            palette,
        }
    }

    /// The value of one band at `t`, 0 to 1.
    #[must_use]
    pub fn band(&self, band: Band) -> f32 {
        self.bands.get(band)
    }

    /// The palette color at `x`.
    #[must_use]
    pub fn pal(&self, x: f32) -> Rgb {
        self.palette.sample(x)
    }
}
