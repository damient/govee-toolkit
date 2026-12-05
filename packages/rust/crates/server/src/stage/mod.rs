//! The scene engine of Stage. `docs/stage.md` is the contract.
//!
//! The module does no I/O: the routes give it the bytes of the files and the
//! times, and the player sends the frames. Its API is not stable.
//!
//! - [`Scene`], [`Track`], [`StagesFile`] and [`MusicData`] are the files, with
//!   their checks.
//! - [`RoomPixels::build`] turns a layout and the device facts into pixels.
//! - [`Music`] reads the music data at any time.
//! - [`EffectHost`] loads an effect script and checks its manifest.
//! - [`Engine`] renders a scene: one frame per call of [`Engine::render`].
//!
//! ```ignore
//! let host = EffectHost::default();
//! let mut modules = Modules::new();
//! modules.insert(host.load(script.as_bytes())?);
//! let music = Arc::new(Music::new(serde_json::from_slice(&music_json)?)?);
//! let room = RoomPixels::build(&stage, &room_lights);
//! let mut engine = Engine::new(scene, &room, music, &modules);
//! let frame = engine.render(12.5);
//! for (device, rgb) in frame.lights() { /* send rgb to device */ }
//! ```

mod check;
mod cue;
mod engine;
mod files;
mod host;
mod layer;
mod music;
mod room;
mod scene;

pub use check::{DURATION_MAX, DURATION_MIN, Problem};
pub use engine::{Engine, Fault, FaultKind, Output, math};
pub use files::{AUDIO_EXTENSIONS, Placement, Stage, StageObject, StagesFile, Track};
pub mod fx;
pub use cue::Cue;
pub(crate) use cue::{due, paint, state_at};
pub use host::{EffectHost, EffectModule, Limits, LoadError, Modules, resolve_params};
pub use music::{Music, MusicData, SILENT_TEMPO, Series, WordData};
pub use room::{DeviceFacts, LightPixels, PixelRecord, RoomLight, RoomPixels};
pub use scene::{
    Blend, Bulbs, DEFAULT_STOPS, Duck, Fade, Layer, LayerPalette, LightSettings, Master, Mode,
    Modulate, PaletteEntry, Row, Scene, ZoneStep, Zones,
};
