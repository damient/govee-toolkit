//! Write light effects for Stage, the scene player of Studio.
//!
//! An effect module is a crate of type `cdylib`, built for
//! `wasm32-unknown-unknown` against this crate. It implements [`Effect`] for
//! each effect, and calls [`export!`] once to list them. The user imports the
//! `.wasm` file in the Library of Studio.
//!
//! ```
//! use govee_toolkit_stage_fx::{
//!     Band, Context, Effect, EffectManifest, Frame, Kind, ParamSpec, Params, Pixel, Rgb, scale,
//! };
//!
//! /// The palette along each fixture, as bright as a band.
//! struct Glow {
//!     by: Band,
//!     floor: f32,
//! }
//!
//! impl Effect for Glow {
//!     fn manifest() -> EffectManifest {
//!         EffectManifest::new("glow", "Glow")
//!             .kinds(&[Kind::Strip, Kind::Lamp])
//!             .param(ParamSpec::band("by", Band::Bass))
//!             .param(ParamSpec::number("floor", 0.1).range(0.0, 1.0).step(0.01))
//!     }
//!
//!     fn create(p: &Params, _: &Context, _: &[Pixel]) -> Result<Self, String> {
//!         Ok(Self {
//!             by: p.band("by"),
//!             floor: p.number("floor"),
//!         })
//!     }
//!
//!     fn pixel(&mut self, px: &Pixel, f: &Frame<'_>, _: &Context) -> Option<Rgb> {
//!         Some(scale(f.pal(px.u), self.floor + f.band(self.by)))
//!     }
//! }
//!
//! govee_toolkit_stage_fx::export! {
//!     id: "demo",
//!     name: "Demo effects",
//!     version: "1.0.0",
//!     effects: [Glow],
//! }
//! ```
//!
//! The host gives each call a fuel budget and each module a memory limit. An
//! effect that panics, or that runs out of fuel, stops for the rest of the
//! playback. `docs/stage.md`, "Interface", pins the ABI.

mod check;
mod color;
mod context;
#[doc(hidden)]
pub mod export;
mod ffi;
mod frame;
mod manifest;
mod music;
mod params;

pub mod abi;

pub use abi::{Bands, Event, Grid, Note, Pixel, Word};
pub use color::{BLACK, Gradient, Rgb, WHITE, hex, hsv, mix, pitch_hue, scale, to_linear};
pub use context::{Bounds, Context, Key, LightInfo, MusicInfo, Section, Span};
pub use frame::{Frame, Palette};
pub use manifest::{
    Band, EffectManifest, Kind, Manifest, ManifestError, ParamSpec, ParamType, is_id,
};
pub use music::{events, notes, words};
pub use params::{ColorSpec, EventSource, LightRef, Params};

/// One effect. The host creates one value per layer, then asks it for each
/// frame while the layer is active.
pub trait Effect: Sized + 'static {
    /// The manifest entry of the effect: its id, name, kinds and parameters.
    fn manifest() -> EffectManifest;

    /// Creates the effect for one layer.
    ///
    /// `pixels` holds the pixels that the layer paints, in room order. The
    /// host checked `params` against the manifest and filled the defaults.
    ///
    /// # Errors
    ///
    /// A sentence for the user. The layer then renders nothing.
    fn create(params: &Params, ctx: &Context, pixels: &[Pixel]) -> Result<Self, String>;

    /// Runs once per frame, before [`Effect::pixel`]. The return multiplies
    /// the opacity of the layer: 0 or less skips the frame.
    fn frame(&mut self, frame: &Frame<'_>, ctx: &Context) -> f32 {
        let _ = (frame, ctx);
        1.0
    }

    /// The color of one pixel, linear RGB 0 to 1, or `None` to leave it.
    fn pixel(&mut self, pixel: &Pixel, frame: &Frame<'_>, ctx: &Context) -> Option<Rgb>;
}
