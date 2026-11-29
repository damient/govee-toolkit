//! The effect host: loads a module on `wasmi`, checks its manifest, and runs
//! one instance per layer.

mod imports;
mod instance;
mod params;

use std::collections::BTreeMap;
use std::sync::Arc;

use govee_toolkit_stage_fx::Manifest;
use govee_toolkit_stage_fx::abi::unpack;
pub(crate) use instance::{Fx, FxError};
pub use params::resolve_params;
use wasmi::{Config, Engine as Wasm, Linker, Module, Store};

use crate::stage::music::Music;

/// The budgets of an effect.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    /// The fuel of `stage_create` and of `stage_manifest`. One unit is about
    /// one instruction.
    pub create_fuel: u64,
    /// The fuel of one `stage_frame`.
    pub frame_fuel: u64,
    /// The largest linear memory of one instance, in bytes.
    pub memory: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            create_fuel: 500_000_000,
            frame_fuel: 50_000_000,
            memory: 64 << 20,
        }
    }
}

/// A fault of a module at its load.
#[derive(Debug, thiserror::Error)]
pub enum LoadError {
    /// The bytes are not a valid WebAssembly module.
    #[error("the file is not a valid WebAssembly module: {0}")]
    Invalid(String),
    /// The module lacks an export of the ABI, or has the wrong signature.
    #[error("the module lacks the export {0}, or its signature is wrong")]
    Export(&'static str),
    /// The module imports something that the host does not give.
    #[error("the module needs something that the host does not give: {0}")]
    Instantiate(String),
    /// `stage_manifest` trapped, or ran out of fuel.
    #[error("the module failed to give its manifest: {0}")]
    Trap(String),
    /// The manifest is not valid JSON, or fails its check.
    #[error("the manifest is wrong: {0}")]
    Manifest(String),
}

/// The host of the effect modules. One per server: it holds the `wasmi`
/// engine that compiles every module.
#[derive(Debug, Clone)]
pub struct EffectHost {
    wasm: Wasm,
    limits: Limits,
}

impl Default for EffectHost {
    fn default() -> Self {
        Self::new(Limits::default())
    }
}

pub(crate) struct HostState {
    pub(crate) music: Option<Arc<Music>>,
    limits: wasmi::StoreLimits,
}

impl EffectHost {
    /// A host with these budgets.
    #[must_use]
    pub fn new(limits: Limits) -> Self {
        let mut config = Config::default();
        config.consume_fuel(true);
        Self {
            wasm: Wasm::new(&config),
            limits,
        }
    }

    /// The budgets of the host.
    #[must_use]
    pub fn limits(&self) -> Limits {
        self.limits
    }

    /// Compiles a module, reads its manifest and checks it.
    ///
    /// # Errors
    ///
    /// A [`LoadError`] that says which step failed.
    pub fn load(&self, wasm: &[u8]) -> Result<EffectModule, LoadError> {
        let module =
            Module::new(&self.wasm, wasm).map_err(|e| LoadError::Invalid(e.to_string()))?;
        let module = EffectModule {
            manifest: Manifest {
                abi: 0,
                id: String::new(),
                name: String::new(),
                version: String::new(),
                effects: Vec::new(),
            },
            module,
            host: self.clone(),
        };
        let mut store = module.store(None);
        let instance = module.instantiate(&mut store)?;
        store
            .set_fuel(self.limits.create_fuel)
            .map_err(|e| LoadError::Trap(e.to_string()))?;
        let call = instance
            .get_typed_func::<(), u64>(&store, "stage_manifest")
            .map_err(|_| LoadError::Export("stage_manifest"))?;
        let packed = call
            .call(&mut store, ())
            .map_err(|e| LoadError::Trap(e.to_string()))?;
        let memory = instance
            .get_memory(&store, "memory")
            .ok_or(LoadError::Export("memory"))?;
        let (ptr, len) = unpack(packed);
        let bytes = memory
            .data(&store)
            .get(ptr as usize..ptr as usize + len as usize)
            .ok_or_else(|| LoadError::Manifest("its place is outside the memory".to_owned()))?;
        let manifest: Manifest =
            serde_json::from_slice(bytes).map_err(|e| LoadError::Manifest(e.to_string()))?;
        manifest
            .check()
            .map_err(|e| LoadError::Manifest(e.to_string()))?;
        Ok(EffectModule { manifest, ..module })
    }
}

/// A compiled module and its checked manifest.
#[derive(Debug, Clone)]
pub struct EffectModule {
    manifest: Manifest,
    module: Module,
    host: EffectHost,
}

impl EffectModule {
    /// The manifest.
    #[must_use]
    pub fn manifest(&self) -> &Manifest {
        &self.manifest
    }

    /// The module id.
    #[must_use]
    pub fn id(&self) -> &str {
        &self.manifest.id
    }

    pub(crate) fn limits(&self) -> Limits {
        self.host.limits
    }

    pub(crate) fn store(&self, music: Option<Arc<Music>>) -> Store<HostState> {
        let limits = wasmi::StoreLimitsBuilder::new()
            .memory_size(self.host.limits.memory)
            .build();
        let mut store = Store::new(&self.host.wasm, HostState { music, limits });
        store.limiter(|s| &mut s.limits);
        store
    }

    pub(crate) fn instantiate(
        &self,
        store: &mut Store<HostState>,
    ) -> Result<wasmi::Instance, LoadError> {
        let mut linker = Linker::<HostState>::new(&self.host.wasm);
        imports::define(&mut linker).map_err(|e| LoadError::Instantiate(e.to_string()))?;
        linker
            .instantiate_and_start(store, &self.module)
            .map_err(|e| LoadError::Instantiate(e.to_string()))
    }
}

/// The loaded modules, by module id.
#[derive(Debug, Clone, Default)]
pub struct Modules(BTreeMap<String, Arc<EffectModule>>);

impl Modules {
    /// No module.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds a module, and replaces one with the same id.
    pub fn insert(&mut self, module: EffectModule) {
        self.0.insert(module.id().to_owned(), Arc::new(module));
    }

    /// Removes a module.
    pub fn remove(&mut self, id: &str) -> Option<Arc<EffectModule>> {
        self.0.remove(id)
    }

    /// The module with this id.
    #[must_use]
    pub fn get(&self, id: &str) -> Option<&Arc<EffectModule>> {
        self.0.get(id)
    }

    /// Every module, by id.
    pub fn iter(&self) -> impl Iterator<Item = &Arc<EffectModule>> {
        self.0.values()
    }
}
