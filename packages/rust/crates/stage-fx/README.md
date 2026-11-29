# govee-toolkit-stage-fx

Write light effects for Stage, the scene player of Studio. An effect
module is a WebAssembly file that the user imports in the Library of Studio.
Stage plays it over the lights of a room, in sync with a music track.

```toml
[lib]
crate-type = ["cdylib"]

[dependencies]
govee-toolkit-stage-fx = "0.1"
```

Implement `Effect` for each effect, and list them once with `export!`:

```rust
use govee_toolkit_stage_fx::{
    Band, Context, Effect, EffectManifest, Frame, Kind, ParamSpec, Params, Pixel, Rgb, scale,
};

struct Glow {
    by: Band,
}

impl Effect for Glow {
    fn manifest() -> EffectManifest {
        EffectManifest::new("glow", "Glow")
            .kinds(&[Kind::Strip, Kind::Lamp])
            .param(ParamSpec::band("by", Band::Bass))
    }

    fn create(p: &Params, _: &Context, _: &[Pixel]) -> Result<Self, String> {
        Ok(Self { by: p.band("by") })
    }

    fn pixel(&mut self, px: &Pixel, f: &Frame<'_>, _: &Context) -> Option<Rgb> {
        Some(scale(f.pal(px.u), f.band(self.by)))
    }
}

govee_toolkit_stage_fx::export! {
    id: "demo",
    name: "Demo effects",
    version: "1.0.0",
    effects: [Glow],
}
```

Build the module:

```bash
cargo build --release --target wasm32-unknown-unknown
```

The file is `target/wasm32-unknown-unknown/release/<crate>.wasm`.

The host gives each call a fuel budget and each instance a memory limit. An
effect that panics, or that runs out of fuel, stops for the rest of the
playback. [`docs/stage.md`](https://github.com/damient/govee-toolkit/blob/main/docs/stage.md),
"Interface", pins the ABI.

[MIT](https://github.com/damient/govee-toolkit/blob/main/LICENSE)
