//! The records of the host imports: events, notes and words.

use super::{Reader, ShortBuffer, put};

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

impl Event {
    /// Appends the record: `t` (f64), `strength` (f32), `index` (u32).
    pub fn encode(&self, out: &mut Vec<u8>) {
        put(out, &self.t.to_le_bytes());
        put(out, &self.strength.to_le_bytes());
        put(out, &self.index.to_le_bytes());
    }

    /// Reads one record.
    ///
    /// # Errors
    ///
    /// [`ShortBuffer`] past the end.
    pub fn decode(r: &mut Reader<'_>) -> Result<Self, ShortBuffer> {
        Ok(Self {
            t: r.f64()?,
            strength: r.f32()?,
            index: r.u32()?,
        })
    }
}

impl Note {
    /// Appends the record: `t0`, `t1` (f64), `midi`, `amplitude` (f32).
    pub fn encode(&self, out: &mut Vec<u8>) {
        put(out, &self.t0.to_le_bytes());
        put(out, &self.t1.to_le_bytes());
        put(out, &self.midi.to_le_bytes());
        put(out, &self.amplitude.to_le_bytes());
    }

    /// Reads one record.
    ///
    /// # Errors
    ///
    /// [`ShortBuffer`] past the end.
    pub fn decode(r: &mut Reader<'_>) -> Result<Self, ShortBuffer> {
        Ok(Self {
            t0: r.f64()?,
            t1: r.f64()?,
            midi: r.f32()?,
            amplitude: r.f32()?,
        })
    }
}

impl Word {
    /// Appends the record: `t0`, `t1`, `end` (f64), `p` (f32), `index` (u32).
    pub fn encode(&self, out: &mut Vec<u8>) {
        put(out, &self.t0.to_le_bytes());
        put(out, &self.t1.to_le_bytes());
        put(out, &self.end.to_le_bytes());
        put(out, &self.p.to_le_bytes());
        put(out, &self.index.to_le_bytes());
    }

    /// Reads one record.
    ///
    /// # Errors
    ///
    /// [`ShortBuffer`] past the end.
    pub fn decode(r: &mut Reader<'_>) -> Result<Self, ShortBuffer> {
        Ok(Self {
            t0: r.f64()?,
            t1: r.f64()?,
            end: r.f64()?,
            p: r.f32()?,
            index: r.u32()?,
        })
    }
}
