//! The effect host: one Luau virtual machine per layer. `docs/stage.md`,
//! "Effects".

mod globals;
mod instance;
mod params;
mod resolve;
mod vm;

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;

pub(crate) use instance::{Fx, FxError};
use mlua::{LuaSerdeExt, Table, Value};
pub use params::resolve_params;

use crate::stage::fx::{Manifest, ParamType};

/// `docs/stage.md`, "Budgets".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    /// The time of the run of the script and of one `create`.
    pub create: Duration,
    /// `frame` and every `pixel` of one layer.
    pub frame: Duration,
    /// Bytes per virtual machine.
    pub memory: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            create: Duration::from_secs(1),
            frame: Duration::from_millis(20),
            memory: 64 << 20,
        }
    }
}

/// A fault of a script at its load.
#[derive(Debug, thiserror::Error)]
pub enum LoadError {
    /// The text is not valid Luau.
    #[error("the script does not compile: {0}")]
    Compile(String),
    /// Also a run out of time.
    #[error("the script failed: {0}")]
    Run(String),
    /// The script returns no valid manifest.
    #[error("the manifest is wrong: {0}")]
    Manifest(String),
}

/// The host of the effect scripts.
#[derive(Debug, Clone, Default)]
pub struct EffectHost {
    limits: Limits,
}

impl EffectHost {
    /// A host with these budgets.
    #[must_use]
    pub fn new(limits: Limits) -> Self {
        Self { limits }
    }

    /// The budgets of the host.
    #[must_use]
    pub fn limits(&self) -> Limits {
        self.limits
    }

    /// Runs the script once, with the `create` budget.
    ///
    /// # Errors
    /// The step that failed.
    pub fn load(&self, source: &[u8]) -> Result<EffectModule, LoadError> {
        let bytecode = vm::compile(source)?;
        let lua = vm::new(self.limits, None).map_err(|e| LoadError::Run(e.to_string()))?;
        let module = vm::run(&lua, &bytecode, self.limits.create)?;
        let manifest = manifest(&lua, &module)?;
        Ok(EffectModule {
            manifest,
            bytecode: Arc::from(bytecode),
            limits: self.limits,
        })
    }
}

fn manifest(lua: &mlua::Lua, module: &Table) -> Result<Manifest, LoadError> {
    let fail = |e: &dyn std::fmt::Display| LoadError::Manifest(e.to_string());
    let options = mlua::serde::de::Options::new().deny_unsupported_types(false);
    let mut manifest: Manifest = lua
        .from_value_with(Value::Table(module.clone()), options)
        .map_err(|e| fail(&e))?;
    empty_lists(&mut manifest);
    manifest.check().map_err(|e| fail(&e))?;
    let effects: Table = module.get("effects").map_err(|e| fail(&e))?;
    for (i, effect) in manifest.effects.iter().enumerate() {
        let table: Table = effects.get(i + 1).map_err(|e| fail(&e))?;
        if !matches!(table.get::<Value>("pixel"), Ok(Value::Function(_))) {
            return Err(LoadError::Manifest(format!(
                "the effect {} has no pixel function",
                effect.id
            )));
        }
    }
    Ok(manifest)
}

/// Luau has one table type: `default = {}` reads as an empty JSON object.
fn empty_lists(manifest: &mut Manifest) {
    let params = manifest.effects.iter_mut().flat_map(|e| &mut e.params);
    for p in params.filter(|p| matches!(p.ty, ParamType::Colors | ParamType::Times)) {
        if p.default.as_object().is_some_and(serde_json::Map::is_empty) {
            p.default = serde_json::Value::Array(Vec::new());
        }
    }
}

/// A compiled script and its checked manifest.
#[derive(Debug, Clone)]
pub struct EffectModule {
    manifest: Manifest,
    bytecode: Arc<[u8]>,
    limits: Limits,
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

    /// Replaces a module with the same id.
    pub fn insert(&mut self, module: EffectModule) {
        self.0.insert(module.id().to_owned(), Arc::new(module));
    }

    /// Replaces a module with the same id. A layer keeps its effect instance
    /// while its module stays the same `Arc`.
    pub fn insert_shared(&mut self, module: Arc<EffectModule>) {
        self.0.insert(module.id().to_owned(), module);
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
