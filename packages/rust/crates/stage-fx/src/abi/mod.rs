//! The binary layouts that cross the boundary between the host and the guest.
//!
//! `docs/stage.md`, "Interface", is the contract. Every number is little
//! endian. The host encodes with the same functions that the guest decodes
//! with.

mod records;

pub use records::{Event, Note, Word};

use crate::color::Rgb;
use crate::manifest::{Band, Kind};

/// The version of the ABI that this crate implements.
pub const ABI: u32 = 1;

/// The module name of the host imports.
pub const IMPORT_MODULE: &str = "stage";

/// The size of a pixel record, in bytes.
pub const PIXEL_SIZE: usize = 48;
/// The size of an event record, in bytes.
pub const EVENT_SIZE: usize = 16;
/// The size of a note record, in bytes.
pub const NOTE_SIZE: usize = 24;
/// The size of a word record, in bytes.
pub const WORD_SIZE: usize = 32;
/// The size of the fixed part of the frame state, in bytes.
pub const FRAME_HEADER: usize = 144;

/// A fault in a buffer that crosses the boundary.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShortBuffer;

impl std::fmt::Display for ShortBuffer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("the buffer is shorter than its layout")
    }
}

impl std::error::Error for ShortBuffer {}

/// Two `u32` in one `u64`: `ptr` in the high half, `len` in the low half.
#[must_use]
pub fn pack(ptr: u32, len: u32) -> u64 {
    (u64::from(ptr) << 32) | u64::from(len)
}

/// The two halves of [`pack`].
#[must_use]
pub fn unpack(v: u64) -> (u32, u32) {
    ((v >> 32) as u32, (v & 0xffff_ffff) as u32)
}

/// Reads little-endian numbers in order.
#[derive(Debug)]
pub struct Reader<'a> {
    buf: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    /// A reader at the start of `buf`.
    #[must_use]
    pub fn new(buf: &'a [u8]) -> Self {
        Self { buf, pos: 0 }
    }

    fn take<const N: usize>(&mut self) -> Result<[u8; N], ShortBuffer> {
        let b = self.buf.get(self.pos..self.pos + N).ok_or(ShortBuffer)?;
        self.pos += N;
        b.try_into().map_err(|_| ShortBuffer)
    }

    /// The next `f64`.
    ///
    /// # Errors
    ///
    /// [`ShortBuffer`] past the end.
    pub fn f64(&mut self) -> Result<f64, ShortBuffer> {
        self.take().map(f64::from_le_bytes)
    }

    /// The next `f32`.
    ///
    /// # Errors
    ///
    /// [`ShortBuffer`] past the end.
    pub fn f32(&mut self) -> Result<f32, ShortBuffer> {
        self.take().map(f32::from_le_bytes)
    }

    /// The next `u32`.
    ///
    /// # Errors
    ///
    /// [`ShortBuffer`] past the end.
    pub fn u32(&mut self) -> Result<u32, ShortBuffer> {
        self.take().map(u32::from_le_bytes)
    }

    /// The next `i32`.
    ///
    /// # Errors
    ///
    /// [`ShortBuffer`] past the end.
    pub fn i32(&mut self) -> Result<i32, ShortBuffer> {
        self.take().map(i32::from_le_bytes)
    }
}

pub(crate) fn put(out: &mut Vec<u8>, b: &[u8]) {
    out.extend_from_slice(b);
}

/// A count to `u32`, saturated. A count never reaches it here.
#[must_use]
pub fn count(n: usize) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}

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
    /// The index of its light in [`Context::lights`](crate::Context::lights).
    pub light: u32,
    /// The index of the pixel in the room.
    pub seed: u32,
}

impl Pixel {
    /// Appends the record: `pos` (3 f32), `u`, `h`, `angle` (f32), `ring`,
    /// `col`, `kind`, `light`, `seed` (u32), 4 reserved bytes at 0.
    pub fn encode(&self, out: &mut Vec<u8>) {
        for x in self.pos {
            put(out, &x.to_le_bytes());
        }
        for x in [self.u, self.h, self.angle] {
            put(out, &x.to_le_bytes());
        }
        for x in [
            self.ring,
            self.col,
            self.kind.code(),
            self.light,
            self.seed,
            0,
        ] {
            put(out, &x.to_le_bytes());
        }
    }

    /// Reads one record.
    ///
    /// # Errors
    ///
    /// [`ShortBuffer`] when `buf` holds less than [`PIXEL_SIZE`] bytes.
    pub fn decode(buf: &[u8]) -> Result<Self, ShortBuffer> {
        let mut r = Reader::new(buf);
        let pos = [r.f32()?, r.f32()?, r.f32()?];
        let (u, h, angle) = (r.f32()?, r.f32()?, r.f32()?);
        let (ring, col, kind) = (r.u32()?, r.u32()?, Kind::from_code(r.u32()?));
        let (light, seed) = (r.u32()?, r.u32()?);
        Ok(Self {
            pos,
            u,
            h,
            angle,
            ring,
            col,
            kind,
            light,
            seed,
        })
    }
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

impl FrameState {
    /// The size of the encoded state, in bytes.
    #[must_use]
    pub fn size(&self) -> usize {
        FRAME_HEADER
            + 12 * (self.palette.current.len() + self.palette.previous.len())
            + 4 * self.spectrum.len()
    }

    /// Replaces `out` with the encoded state. The layout is in `docs/stage.md`.
    pub fn encode(&self, out: &mut Vec<u8>) {
        out.clear();
        put(out, &self.t.to_le_bytes());
        put(out, &self.dt.to_le_bytes());
        put(out, &self.period.to_le_bytes());
        put(out, &self.tempo.to_le_bytes());
        for x in self.bands.0 {
            put(out, &x.to_le_bytes());
        }
        for g in [self.beat, self.bar] {
            put(out, &g.index.to_le_bytes());
            put(out, &g.phase.to_le_bytes());
            put(out, &g.total.to_le_bytes());
        }
        for x in self.chroma {
            put(out, &x.to_le_bytes());
        }
        put(out, &self.palette.mix.to_le_bytes());
        put(out, &count(self.palette.current.len()).to_le_bytes());
        put(out, &count(self.palette.previous.len()).to_le_bytes());
        put(out, &count(self.spectrum.len()).to_le_bytes());
        for c in self.palette.current.iter().chain(&self.palette.previous) {
            for x in c {
                put(out, &x.to_le_bytes());
            }
        }
        for x in &self.spectrum {
            put(out, &x.to_le_bytes());
        }
    }

    /// Reads an encoded state into `self`, and keeps the allocations.
    ///
    /// # Errors
    ///
    /// [`ShortBuffer`] when `buf` is shorter than its counts say.
    pub fn decode_into(&mut self, buf: &[u8]) -> Result<(), ShortBuffer> {
        let mut r = Reader::new(buf);
        self.t = r.f64()?;
        self.dt = r.f64()?;
        self.period = r.f32()?;
        self.tempo = r.f32()?;
        for x in &mut self.bands.0 {
            *x = r.f32()?;
        }
        for g in [&mut self.beat, &mut self.bar] {
            *g = Grid {
                index: r.i32()?,
                phase: r.f32()?,
                total: r.f32()?,
            };
        }
        for x in &mut self.chroma {
            *x = r.f32()?;
        }
        self.palette.mix = r.f32()?;
        let (cur, prev, spec) = (r.u32()? as usize, r.u32()? as usize, r.u32()? as usize);
        if buf.len() < FRAME_HEADER + 12 * (cur + prev) + 4 * spec {
            return Err(ShortBuffer);
        }
        for (list, n) in [
            (&mut self.palette.current, cur),
            (&mut self.palette.previous, prev),
        ] {
            list.clear();
            for _ in 0..n {
                list.push([r.f32()?, r.f32()?, r.f32()?]);
            }
        }
        self.spectrum.clear();
        for _ in 0..spec {
            self.spectrum.push(r.f32()?);
        }
        Ok(())
    }
}
