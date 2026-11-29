//! An effect that exercises the guest SDK: parameters, the context, the
//! palette, and the three host imports.

use govee_toolkit_stage_fx::{
    ColorSpec, Context, Effect, EffectManifest, EventSource, Frame, Kind, ParamSpec, Params,
    Pixel, Rgb, notes, scale, words,
};

struct Probe {
    color: ColorSpec,
    level: f32,
    on: EventSource,
    seen: usize,
}

impl Effect for Probe {
    fn manifest() -> EffectManifest {
        EffectManifest::new("probe", "Probe")
            .kinds(&[Kind::Strip, Kind::Bulb])
            .param(ParamSpec::color("color", 0.0))
            .param(ParamSpec::number("level", 1.0).range(0.0, 1.0))
            .param(ParamSpec::event("on", "kick"))
    }

    fn create(p: &Params, ctx: &Context, pixels: &[Pixel]) -> Result<Self, String> {
        if ctx.lights.len() != 2 || pixels.is_empty() {
            return Err(format!("{} lights, {} pixels", ctx.lights.len(), pixels.len()));
        }
        if words("hey", 0.0, 4.0).len() != 1 || notes("bass", 2.0, 2.1).len() != 1 {
            return Err("the music imports answer wrong".to_owned());
        }
        Ok(Self { color: p.color("color"), level: p.number("level"), on: p.event("on"), seen: 0 })
    }

    fn frame(&mut self, f: &Frame<'_>, _: &Context) -> f32 {
        self.seen += self.on.between(f.t - f.dt, f.t).len();
        if self.seen == 0 { 0.0 } else { 1.0 }
    }

    fn pixel(&mut self, _: &Pixel, f: &Frame<'_>, _: &Context) -> Option<Rgb> {
        Some(scale(self.color.resolve(f.palette), self.level))
    }
}

struct Refuse;

impl Effect for Refuse {
    fn manifest() -> EffectManifest {
        EffectManifest::new("refuse", "Refuse")
    }

    fn create(_: &Params, _: &Context, _: &[Pixel]) -> Result<Self, String> {
        Err("refused on purpose".to_owned())
    }

    fn pixel(&mut self, _: &Pixel, _: &Frame<'_>, _: &Context) -> Option<Rgb> {
        None
    }
}

govee_toolkit_stage_fx::export! {
    id: "sdk-test",
    name: "SDK test",
    version: "0.1.0",
    effects: [Probe, Refuse],
}
