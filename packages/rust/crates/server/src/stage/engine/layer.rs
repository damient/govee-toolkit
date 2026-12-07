//! One layer at run time: the pixels that it paints, its effect instance,
//! and the state of its `mod` and `duck`.

use std::sync::Arc;

use serde_json::{Map, Value};

use super::math::{Timeline, duck_windows};
use super::{Fault, FaultKind};
use crate::stage::fx::{Context, Pixel, Span};
use crate::stage::host::{EffectModule, Fx, FxError, Modules, resolve_params};
use crate::stage::music::Music;
use crate::stage::scene::{Layer, LayerPalette};

/// What the creation of an effect needs. Two layers with equal requests get
/// equal effects, so a live edit that keeps the request keeps the instance.
#[derive(Debug, Clone)]
pub(super) struct Request {
    module: Arc<EffectModule>,
    effect: usize,
    params: Map<String, Value>,
    ctx: Context,
    pixels: Vec<Pixel>,
}

impl PartialEq for Request {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.module, &other.module)
            && self.effect == other.effect
            && self.params == other.params
            && self.ctx == other.ctx
            && self.pixels == other.pixels
    }
}

/// A layer stops when it runs out of time on `OVERRUNS` of its last
/// `WINDOW` frames. The budget is wall time: a thread that loses the
/// processor under load runs out of time on some frames, and each of these
/// frames paints nothing. Measured on a 10-core computer with 40 busy
/// processes: a frame of 1 ms took up to 120 ms, 3 frames in a row went
/// over 20 ms, and 5 of 10 did not.
const OVERRUNS: u32 = 5;
const WINDOW: u32 = 10;

#[derive(Debug)]
pub(super) struct LayerRt {
    pub(super) layer: Layer,
    /// The room indices of the pixels that the layer paints.
    pub(super) hit: Vec<usize>,
    pub(super) request: Option<Request>,
    pub(super) fx: Option<Fx>,
    pub(super) fault: Option<Fault>,
    pub(super) palette: Option<Timeline>,
    /// From [`duck_windows`].
    pub(super) duck: Vec<(f64, f64)>,
    /// The follower of `mod`.
    pub(super) env: f32,
    /// The follower of `duck`.
    pub(super) duck_env: f32,
    /// `r, g, b, w` per hit pixel, from the last frame.
    pub(super) out: Vec<f32>,
    /// One bit per frame, the last frame in bit 0: 1 when it ran out of time.
    pub(super) overruns: u32,
}

fn fault(layer: &Layer, kind: FaultKind, message: impl Into<String>) -> Fault {
    Fault {
        layer: layer.id.clone(),
        effect: layer.effect.clone(),
        kind,
        message: message.into(),
    }
}

impl LayerRt {
    /// Prepares a layer: its pixels, its palette, its words, and the request
    /// of its effect. Creates nothing yet.
    pub(super) fn prepare(
        layer: &Layer,
        pixels: &[Pixel],
        ctx: &Context,
        modules: &Modules,
        music: &Music,
    ) -> Self {
        let palette = match &layer.palette {
            Some(LayerPalette::Stops(s)) => Some(Timeline::fixed(s)),
            Some(LayerPalette::Timeline(t)) => Some(Timeline::new(t)),
            None => None,
        };
        let duck = layer
            .duck
            .as_ref()
            .map(|d| duck_windows(&music.word_spans(&d.words, &d.add), d.release))
            .unwrap_or_default();
        let mut rt = Self {
            layer: layer.clone(),
            hit: Vec::new(),
            request: None,
            fx: None,
            fault: None,
            palette,
            duck,
            env: 0.0,
            duck_env: 0.0,
            out: Vec::new(),
            overruns: 0,
        };
        if layer.effect.is_empty() {
            return rt;
        }
        let found = layer.effect_ref().and_then(|(m, e)| {
            let module = modules.get(m)?;
            let (index, manifest) = module.manifest().effect(e)?;
            Some((module, index, manifest))
        });
        let Some((module, index, manifest)) = found else {
            rt.fault = Some(fault(
                layer,
                FaultKind::MissingEffect,
                "the effect is not imported",
            ));
            return rt;
        };
        let params = match resolve_params(manifest, &layer.params) {
            Ok(p) => p,
            Err(why) => {
                rt.fault = Some(fault(layer, FaultKind::Params, why));
                return rt;
            }
        };
        let kinds = layer.kinds.as_deref().unwrap_or(&manifest.kinds);
        rt.hit = pixels
            .iter()
            .enumerate()
            .filter(|(_, p)| kinds.is_empty() || kinds.contains(&p.kind))
            .filter(|(_, p)| {
                let device = ctx
                    .lights
                    .get(p.light as usize)
                    .map(|l| l.id.as_str())
                    .unwrap_or_default();
                layer
                    .only
                    .as_ref()
                    .is_none_or(|only| only.iter().any(|d| d == device))
            })
            .map(|(i, _)| i)
            .collect();
        let mut ctx = ctx.clone();
        ctx.layer = Span {
            from: layer.from,
            to: layer.to.unwrap_or(music.duration()),
        };
        let hit = rt
            .hit
            .iter()
            .filter_map(|i| pixels.get(*i).copied())
            .collect();
        rt.request = Some(Request {
            module: Arc::clone(module),
            effect: index,
            params,
            ctx,
            pixels: hit,
        });
        rt
    }

    /// Creates the effect from the request, and drops any instance before.
    pub(super) fn create(&mut self, music: &Arc<Music>) {
        self.fx = None;
        let Some(r) = &self.request else { return };
        if self.hit.is_empty() {
            return;
        }
        match Fx::new(
            &r.module,
            Arc::clone(music),
            r.effect,
            &r.params,
            &r.ctx,
            &r.pixels,
        ) {
            Ok(fx) => {
                self.fx = Some(fx);
                self.fault = None;
                self.overruns = 0;
            }
            Err(e) => self.stop(&e),
        }
    }

    /// Records a frame that ran out of time. Answers `true` when the layer
    /// skips the frame, `false` when it must stop.
    pub(super) fn skip_overrun(&mut self) -> bool {
        self.overruns = (self.overruns << 1) | 1;
        (self.overruns & ((1 << WINDOW) - 1)).count_ones() < OVERRUNS
    }

    /// Stops the effect for the rest of the playback, and records why.
    pub(super) fn stop(&mut self, e: &FxError) {
        self.fx = None;
        let (kind, message) = match e {
            FxError::Create(m) => (FaultKind::Create, m.clone()),
            FxError::Budget => (FaultKind::Budget, "the effect ran out of time".to_owned()),
            FxError::Error(m) => (FaultKind::Error, m.clone()),
        };
        self.fault = Some(fault(&self.layer, kind, message));
    }

    /// Takes the instance and the followers of `old` when the two requests
    /// are equal.
    pub(super) fn adopt(&mut self, old: &mut Self) -> bool {
        // `hit` follows from the pixels of the request: the seed of a pixel
        // is its room index.
        if self.request.is_none() || self.request != old.request {
            return false;
        }
        self.fx = old.fx.take();
        self.fault = old.fault.take();
        self.env = old.env;
        self.duck_env = old.duck_env;
        true
    }
}
