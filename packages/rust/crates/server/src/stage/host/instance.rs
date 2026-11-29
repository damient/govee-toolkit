//! One instance of an effect: its own store, its own memory, one handle.
//!
//! One instance per layer keeps a trap in one layer away from the others.

use std::sync::Arc;

use govee_toolkit_stage_fx::abi::unpack;
use wasmi::{Instance, Memory, Store, TrapCode, TypedFunc};

use super::{EffectModule, HostState};
use crate::stage::music::Music;

/// Why an instance stopped.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum FxError {
    /// `stage_create` refused, with the text of `stage_error`.
    Create(String),
    /// The call ran out of fuel.
    Fuel,
    /// The call trapped, or broke the ABI.
    Trap(String),
}

pub(crate) struct Fx {
    store: Store<HostState>,
    memory: Memory,
    inbox: TypedFunc<u32, u32>,
    frame: TypedFunc<(u32, u32), i32>,
    output: TypedFunc<u32, u32>,
    handle: u32,
    pixels: usize,
    fuel: u64,
}

impl std::fmt::Debug for Fx {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Fx")
            .field("handle", &self.handle)
            .field("pixels", &self.pixels)
            .finish_non_exhaustive()
    }
}

fn trap(e: &wasmi::Error) -> FxError {
    if e.as_trap_code() == Some(TrapCode::OutOfFuel) {
        FxError::Fuel
    } else {
        FxError::Trap(e.to_string())
    }
}

fn func<P: wasmi::WasmParams, R: wasmi::WasmResults>(
    instance: Instance,
    store: &Store<HostState>,
    name: &'static str,
) -> Result<TypedFunc<P, R>, FxError> {
    instance
        .get_typed_func(store, name)
        .map_err(|_| FxError::Trap(format!("the module lacks the export {name}")))
}

impl Fx {
    /// Instantiates the module and creates effect `effect` from a request:
    /// the params JSON, the context JSON, then `pixels` pixel records.
    pub(crate) fn new(
        module: &EffectModule,
        music: Arc<Music>,
        effect: u32,
        request: &[u8],
        (params_len, ctx_len, pixels): (u32, u32, u32),
    ) -> Result<Self, FxError> {
        let mut store = module.store(Some(music));
        let instance = module
            .instantiate(&mut store)
            .map_err(|e| FxError::Trap(e.to_string()))?;
        let memory = instance
            .get_memory(&store, "memory")
            .ok_or_else(|| FxError::Trap("the module exports no memory".to_owned()))?;
        let inbox = func::<u32, u32>(instance, &store, "stage_inbox")?;
        let create = func::<(u32, u32, u32, u32), i32>(instance, &store, "stage_create")?;
        let error = func::<(), u64>(instance, &store, "stage_error")?;
        let limits = module.limits();
        let mut fx = Self {
            frame: func(instance, &store, "stage_frame")?,
            output: func(instance, &store, "stage_output")?,
            store,
            memory,
            inbox,
            handle: 0,
            pixels: pixels as usize,
            fuel: limits.frame_fuel,
        };
        fx.store
            .set_fuel(limits.create_fuel)
            .map_err(|e| trap(&e))?;
        fx.send(request)?;
        let handle = create
            .call(&mut fx.store, (effect, params_len, ctx_len, pixels))
            .map_err(|e| trap(&e))?;
        let Ok(h) = u32::try_from(handle) else {
            let (ptr, len) = unpack(error.call(&mut fx.store, ()).map_err(|e| trap(&e))?);
            let text = fx
                .memory
                .data(&fx.store)
                .get(ptr as usize..ptr as usize + len as usize)
                .map(|b| String::from_utf8_lossy(b).into_owned())
                .unwrap_or_default();
            return Err(FxError::Create(text));
        };
        fx.handle = h;
        Ok(fx)
    }

    /// Writes `bytes` into the inbox of the guest.
    fn send(&mut self, bytes: &[u8]) -> Result<u32, FxError> {
        let len = u32::try_from(bytes.len())
            .map_err(|_| FxError::Trap("the request is too large".to_owned()))?;
        let ptr = self
            .inbox
            .call(&mut self.store, len)
            .map_err(|e| trap(&e))?;
        self.memory
            .write(&mut self.store, ptr as usize, bytes)
            .map_err(|_| FxError::Trap("the inbox is outside the memory".to_owned()))?;
        Ok(len)
    }

    /// Runs one frame from an encoded frame state. Fills `out` with
    /// `r, g, b, w` per pixel, and returns the alpha of the effect.
    pub(crate) fn frame(&mut self, state: &[u8], out: &mut Vec<f32>) -> Result<f32, FxError> {
        self.store.set_fuel(self.fuel).map_err(|e| trap(&e))?;
        let len = self.send(state)?;
        let rc = self
            .frame
            .call(&mut self.store, (self.handle, len))
            .map_err(|e| trap(&e))?;
        if rc < 0 {
            return Err(FxError::Trap(format!("stage_frame returned {rc}")));
        }
        let ptr = self
            .output
            .call(&mut self.store, self.handle)
            .map_err(|e| trap(&e))? as usize;
        let size = 4 * (1 + 4 * self.pixels);
        let bytes = self
            .memory
            .data(&self.store)
            .get(ptr..ptr + size)
            .ok_or_else(|| FxError::Trap("the output is outside the memory".to_owned()))?;
        let mut floats = bytes
            .as_chunks::<4>()
            .0
            .iter()
            .map(|b| f32::from_le_bytes(*b));
        let alpha = floats.next().unwrap_or(0.0);
        out.clear();
        out.extend(floats);
        Ok(alpha)
    }
}
