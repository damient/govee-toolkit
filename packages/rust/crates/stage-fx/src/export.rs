//! The runtime behind [`export!`](crate::export): the guest side of the ABI.
//!
//! The macro generates the exported functions, and each one calls into this
//! module. The guest owns every buffer that the host reads or writes: the
//! inbox, the manifest, the error text and the output of each instance. The
//! host learns their offsets from the exports.

use std::cell::RefCell;

use crate::abi::{self, FrameState, PIXEL_SIZE, Pixel, pack};
use crate::context::Context;
use crate::frame::{Frame, Palette};
use crate::manifest::{EffectManifest, Manifest};
use crate::params::Params;
use crate::{Effect, Rgb};

/// The return of `stage_create` for a request that does not decode.
pub const ERR_REQUEST: i32 = -1;
/// The return of `stage_create` for an effect index past the list.
pub const ERR_EFFECT: i32 = -2;
/// The return of `stage_create` when [`Effect::create`] fails.
pub const ERR_CREATE: i32 = -3;
/// The return of `stage_frame` for an unknown handle or a short state.
pub const ERR_FRAME: i32 = -4;

/// The module facts that the macro receives.
#[derive(Debug)]
pub struct ModuleInfo {
    /// The module id.
    pub id: &'static str,
    /// The module name.
    pub name: &'static str,
    /// The module version.
    pub version: &'static str,
}

trait Dyn {
    fn frame(&mut self, f: &Frame<'_>, ctx: &Context) -> f32;
    fn pixel(&mut self, p: &Pixel, f: &Frame<'_>, ctx: &Context) -> Option<Rgb>;
}

impl<E: Effect> Dyn for E {
    fn frame(&mut self, f: &Frame<'_>, ctx: &Context) -> f32 {
        Effect::frame(self, f, ctx)
    }

    fn pixel(&mut self, p: &Pixel, f: &Frame<'_>, ctx: &Context) -> Option<Rgb> {
        Effect::pixel(self, p, f, ctx)
    }
}

type Create = fn(&Params, &Context, &[Pixel]) -> Result<Box<dyn Dyn>, String>;

/// One effect of the module: what the macro lists.
pub struct Entry {
    manifest: fn() -> EffectManifest,
    create: Create,
}

impl std::fmt::Debug for Entry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Entry")
    }
}

fn create_boxed<E: Effect>(
    p: &Params,
    ctx: &Context,
    px: &[Pixel],
) -> Result<Box<dyn Dyn>, String> {
    E::create(p, ctx, px).map(|e| Box::new(e) as Box<dyn Dyn>)
}

/// The entry of one effect type.
#[must_use]
pub const fn entry<E: Effect>() -> Entry {
    Entry {
        manifest: E::manifest,
        create: create_boxed::<E>,
    }
}

struct Instance {
    fx: Box<dyn Dyn>,
    ctx: Context,
    pixels: Vec<Pixel>,
    state: FrameState,
    palette: Palette,
    /// `alpha`, then `r, g, b, w` per pixel.
    out: Vec<f32>,
}

#[derive(Default)]
struct State {
    manifest: String,
    error: String,
    inbox: Vec<u8>,
    instances: Vec<Option<Instance>>,
}

thread_local! {
    static STATE: RefCell<State> = RefCell::new(State::default());
}

fn offset<T>(b: &[T]) -> u32 {
    u32::try_from(b.as_ptr() as usize).unwrap_or(0)
}

/// The manifest of the module.
#[must_use]
pub fn build_manifest(info: &ModuleInfo, entries: &[Entry]) -> Manifest {
    Manifest {
        abi: abi::ABI,
        id: info.id.to_owned(),
        name: info.name.to_owned(),
        version: info.version.to_owned(),
        effects: entries.iter().map(|e| (e.manifest)()).collect(),
    }
}

/// `stage_manifest`.
#[must_use]
pub fn manifest(info: &ModuleInfo, entries: &[Entry]) -> u64 {
    STATE.with_borrow_mut(|s| {
        if s.manifest.is_empty() {
            s.manifest = serde_json::to_string(&build_manifest(info, entries)).unwrap_or_default();
        }
        pack(offset(s.manifest.as_bytes()), abi::count(s.manifest.len()))
    })
}

/// `stage_inbox`.
#[must_use]
pub fn inbox(len: u32) -> u32 {
    STATE.with_borrow_mut(|s| {
        s.inbox.clear();
        s.inbox.resize(len as usize, 0);
        offset(&s.inbox)
    })
}

/// `stage_error`.
#[must_use]
pub fn error() -> u64 {
    STATE.with_borrow(|s| pack(offset(s.error.as_bytes()), abi::count(s.error.len())))
}

/// `stage_create`.
#[must_use]
pub fn create(entries: &[Entry], effect: u32, params_len: u32, ctx_len: u32, count: u32) -> i32 {
    STATE.with_borrow_mut(
        |s| match create_in(s, entries, effect, params_len, ctx_len, count) {
            Ok(handle) => handle,
            Err((code, why)) => {
                s.error = why;
                code
            }
        },
    )
}

fn create_in(
    s: &mut State,
    entries: &[Entry],
    effect: u32,
    params_len: u32,
    ctx_len: u32,
    count: u32,
) -> Result<i32, (i32, String)> {
    let bad = |why: &str| (ERR_REQUEST, why.to_owned());
    let (p, c, n) = (params_len as usize, ctx_len as usize, count as usize);
    let params = s.inbox.get(..p).ok_or_else(|| bad("the inbox is short"))?;
    let params = Params::from_json(params).map_err(|e| bad(&e))?;
    let ctx = s
        .inbox
        .get(p..p + c)
        .ok_or_else(|| bad("the inbox is short"))?;
    let ctx: Context = serde_json::from_slice(ctx).map_err(|e| bad(&e.to_string()))?;
    let raw = s
        .inbox
        .get(p + c..p + c + n * PIXEL_SIZE)
        .ok_or_else(|| bad("the inbox is short"))?;
    let pixels = raw
        .as_chunks::<PIXEL_SIZE>()
        .0
        .iter()
        .map(|b| Pixel::decode(b))
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| bad(&e.to_string()))?;
    let entry = entries
        .get(effect as usize)
        .ok_or_else(|| (ERR_EFFECT, format!("no effect at index {effect}")))?;
    let fx = (entry.create)(&params, &ctx, &pixels).map_err(|e| (ERR_CREATE, e))?;
    let instance = Instance {
        fx,
        ctx,
        out: vec![0.0; 1 + 4 * pixels.len()],
        pixels,
        state: FrameState::default(),
        palette: Palette::default(),
    };
    let slot = s
        .instances
        .iter()
        .position(Option::is_none)
        .unwrap_or(s.instances.len());
    if slot == s.instances.len() {
        s.instances.push(None);
    }
    if let Some(entry) = s.instances.get_mut(slot) {
        *entry = Some(instance);
    }
    i32::try_from(slot).map_err(|_| bad("too many instances"))
}

/// `stage_frame`.
#[must_use]
pub fn frame(handle: u32, len: u32) -> i32 {
    STATE.with_borrow_mut(|s| {
        let State {
            inbox,
            instances,
            error,
            ..
        } = s;
        let Some(Some(i)) = instances.get_mut(handle as usize) else {
            "unknown handle".clone_into(error);
            return ERR_FRAME;
        };
        let Some(buf) = inbox.get(..len as usize) else {
            "the inbox is short".clone_into(error);
            return ERR_FRAME;
        };
        if let Err(e) = i.state.decode_into(buf) {
            *error = e.to_string();
            return ERR_FRAME;
        }
        i.palette.update(&i.state.palette);
        let f = Frame::new(&i.state, &i.palette);
        let alpha = i.fx.frame(&f, &i.ctx);
        let (head, rest) = i.out.split_at_mut(1);
        if let Some(a) = head.first_mut() {
            *a = alpha;
        }
        for (p, o) in i.pixels.iter().zip(rest.as_chunks_mut::<4>().0) {
            let c = i.fx.pixel(p, &f, &i.ctx);
            let (rgb, w) = c.map_or(([0.0; 3], 0.0), |c| (c, 1.0));
            *o = [rgb[0], rgb[1], rgb[2], w];
        }
        0
    })
}

/// `stage_output`.
#[must_use]
pub fn output(handle: u32) -> u32 {
    STATE.with_borrow(|s| match s.instances.get(handle as usize) {
        Some(Some(i)) => offset(&i.out),
        _ => 0,
    })
}

/// `stage_drop`.
pub fn drop_instance(handle: u32) {
    STATE.with_borrow_mut(|s| {
        if let Some(slot) = s.instances.get_mut(handle as usize) {
            *slot = None;
        }
    });
}

/// Exports the effects of a module. Call it once, at the root of the effect
/// crate, built as a `cdylib` for `wasm32-unknown-unknown`.
///
/// ```ignore
/// govee_toolkit_stage_fx::export! {
///     id: "poc",
///     name: "POC effects",
///     version: "1.0.0",
///     effects: [Flame, Pulse],
/// }
/// ```
///
/// The macro generates the exports of `docs/stage.md`, "Interface". Each
/// one is a `#[unsafe(no_mangle)] extern "C" fn`: an effect crate that
/// forbids `unsafe_code` must allow it where it calls the macro.
#[macro_export]
macro_rules! export {
    (
        id: $id:literal,
        name: $name:literal,
        version: $version:literal,
        effects: [$($fx:ty),+ $(,)?] $(,)?
    ) => {
        const _: () = {
            use $crate::export as rt;
            static INFO: rt::ModuleInfo = rt::ModuleInfo { id: $id, name: $name, version: $version };
            static ENTRIES: &[rt::Entry] = &[$(rt::entry::<$fx>()),+];

            #[unsafe(no_mangle)]
            pub extern "C" fn stage_manifest() -> u64 {
                rt::manifest(&INFO, ENTRIES)
            }
            #[unsafe(no_mangle)]
            pub extern "C" fn stage_inbox(len: u32) -> u32 {
                rt::inbox(len)
            }
            #[unsafe(no_mangle)]
            pub extern "C" fn stage_create(effect: u32, params: u32, ctx: u32, pixels: u32) -> i32 {
                rt::create(ENTRIES, effect, params, ctx, pixels)
            }
            #[unsafe(no_mangle)]
            pub extern "C" fn stage_frame(handle: u32, len: u32) -> i32 {
                rt::frame(handle, len)
            }
            #[unsafe(no_mangle)]
            pub extern "C" fn stage_output(handle: u32) -> u32 {
                rt::output(handle)
            }
            #[unsafe(no_mangle)]
            pub extern "C" fn stage_drop(handle: u32) {
                rt::drop_instance(handle)
            }
            #[unsafe(no_mangle)]
            pub extern "C" fn stage_error() -> u64 {
                rt::error()
            }
        };
    };
}
