//! The values that an effect script sees: `docs/stage.md`, "Effects".

mod check;
mod color;
mod context;
mod frame;
mod manifest;
mod records;

pub(crate) use color::color;
pub use color::{BLACK, Gradient, Rgb, WHITE, hex, hsv, mix, pitch_hue, scale, to_linear};
pub use context::{Bounds, Context, Key, LightInfo, MusicInfo, Section, Span};
pub use frame::Palette;
pub use manifest::{
    Band, EffectManifest, Kind, Manifest, ManifestError, ParamSpec, ParamType, is_id,
};
pub use records::{Bands, Event, FrameState, Grid, Note, PaletteState, Pixel, Word};
