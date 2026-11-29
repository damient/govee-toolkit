//! The values that the host gives an effect: the pixels, the frame state and
//! the records of the music.

use super::color::Rgb;
use super::manifest::{Band, Kind};

/// One pixel of the room, as the effect sees it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pixel {
    /// The position in metres, after the `zoom` of its light.
    pub pos: [f32; 3],
    /// 0 to 1 along the fixture.
    pub u: f32,
    /// 0 to 1 up a lamp, 0.5 for other kinds.
    pub h: f32,
    /// Radians about a lamp, from `facing`.
    pub angle: f32,
    /// The ring of a lamp, 0 at the bottom.
    pub ring: u32,
    /// The column of a lamp, or the index along a strip.
    pub col: u32,
    /// The kind of the fixture.
    pub kind: Kind,
    /// The index of its light in [`Context::lights`](super::Context::lights).
    pub light: u32,
    /// The index of the pixel in the room.
    pub seed: u32,
}

/// The value of each band at one time, 0 to 1.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Bands(pub [f32; 8]);

impl Bands {
    /// The value of one band.
    #[must_use]
    pub fn get(&self, band: Band) -> f32 {
        let i = Band::ALL.iter().position(|b| *b == band).unwrap_or(0);
        self.0.get(i).copied().unwrap_or(0.0)
    }
}

/// The place of a time in a grid of beats or of bars.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Grid {
    /// The index of the last mark at or before the time, -1 before the first.
    pub index: i32,
    /// 0 to 1 from that mark to the next.
    pub phase: f32,
    /// `index + phase`.
    pub total: f32,
}

/// The palette at one time: the stops of the current and of the previous
/// palette, and the mix from the previous one to the current one.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PaletteState {
    /// The stops of the current palette.
    pub current: Vec<Rgb>,
    /// The stops of the previous palette. Empty when `mix` is 1.
    pub previous: Vec<Rgb>,
    /// 0 to 1: 1 shows the current palette alone.
    pub mix: f32,
}

/// What the host gives an effect for each frame.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct FrameState {
    /// The time of the music, in seconds.
    pub t: f64,
    /// The time since the previous frame, in seconds.
    pub dt: f64,
    /// The time between two beats, in seconds.
    pub period: f32,
    /// The tempo, in beats per minute.
    pub tempo: f32,
    /// The bands at `t`.
    pub bands: Bands,
    /// The beat grid at `t`.
    pub beat: Grid,
    /// The bar grid at `t`.
    pub bar: Grid,
    /// The chroma of the current beat, 12 values 0 to 1, C first.
    pub chroma: [f32; 12],
    /// The spectrum at `t`, one value 0 to 1 per band of `spectrum`.
    pub spectrum: Vec<f32>,
    /// The palette at `t`.
    pub palette: PaletteState,
}

/// An event of the music.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Event {
    /// The time, in seconds.
    pub t: f64,
    /// 0 to 1.
    pub strength: f32,
    /// The index of the event in its kind.
    pub index: u32,
}

/// A note of one stem.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Note {
    /// The start, in seconds.
    pub t0: f64,
    /// The end, in seconds.
    pub t1: f64,
    /// The MIDI pitch.
    pub midi: f32,
    /// 0 to 1.
    pub amplitude: f32,
}

/// A sung word.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Word {
    /// The start of the word, in seconds.
    pub t0: f64,
    /// The end of the transcribed word, in seconds.
    pub t1: f64,
    /// The end of the sung word, in seconds: 0.2 s after `t0` at least.
    pub end: f64,
    /// The probability of the transcription, 0 to 1.
    pub p: f32,
    /// The index of the word in `words`.
    pub index: u32,
}
