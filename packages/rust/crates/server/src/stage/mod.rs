//! The scene engine of Stage. `docs/stage.md` is the contract.
//!
//! The module does no I/O: the routes give it the bytes of the files and the
//! times, and the player sends the frames.

mod beam;
mod check;
mod cue;
mod engine;
mod files;
mod host;
mod layer;
mod music;
mod room;
mod scene;
pub(crate) mod vec3;

pub use check::{DURATION_MAX, DURATION_MIN, Problem};
pub use engine::{Engine, Fault, FaultKind, Output};
pub use files::{
    AUDIO_EXTENSIONS, BlockShape, Floor, Foliage, Leaf, ObjectKind, Placement, Stage, StageObject,
    StagesFile, Track,
};
pub mod fx;
pub use cue::Cue;
pub(crate) use cue::{Cues, paint};
pub use host::{EffectHost, EffectModule, Limits, LoadError, Modules, resolve_params};
pub use music::{Music, MusicData, SILENT_TEMPO, Series, WordData};
pub use room::{DeviceFacts, LightPixels, PixelRecord, RoomLight, RoomPixels};
pub use scene::{
    Blend, Bulbs, DEFAULT_STOPS, Duck, Fade, Layer, LayerPalette, Lens, LightSettings, Master,
    Mode, Modulate, PaletteEntry, Row, Scene, ZoneStep, Zones,
};
