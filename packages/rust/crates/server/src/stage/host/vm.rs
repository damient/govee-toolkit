//! The virtual machine of a script: Luau in a sandbox, with a memory limit
//! and a time limit per call.

use std::cell::Cell;
use std::sync::Arc;
use std::time::{Duration, Instant};

use mlua::chunk::{ChunkMode, Compiler};
use mlua::{Lua, LuaOptions, StdLib, Table, VmState};

use super::{Limits, LoadError, globals};
use crate::stage::music::Music;

/// The text of the error that the interrupt raises.
pub(super) const OUT_OF_TIME: &str = "the effect ran out of time";

/// The end of the current call. The interrupt of Luau checks it at each
/// call and at each loop.
pub(super) struct Deadline {
    at: Cell<Option<Instant>>,
    hit: Cell<bool>,
}

/// Compiles a script to bytecode.
pub(super) fn compile(source: &[u8]) -> Result<Vec<u8>, LoadError> {
    Compiler::new()
        .set_optimization_level(2)
        .compile(source)
        .map_err(|e| LoadError::Compile(e.to_string()))
}

/// A new machine: the safe libraries, the globals of the host, then the
/// sandbox, which makes the libraries and the globals read only. No
/// library reaches a file, the network or the clock.
pub(super) fn new(limits: Limits, music: Option<Arc<Music>>) -> mlua::Result<Lua> {
    let libs = StdLib::MATH
        | StdLib::STRING
        | StdLib::TABLE
        | StdLib::UTF8
        | StdLib::BIT
        | StdLib::BUFFER
        | StdLib::VECTOR;
    let lua = Lua::new_with(libs, LuaOptions::default())?;
    lua.set_memory_limit(limits.memory)?;
    lua.set_app_data(Deadline {
        at: Cell::new(None),
        hit: Cell::new(false),
    });
    lua.set_interrupt(|lua| {
        let Some(deadline) = lua.app_data_ref::<Deadline>() else {
            return Ok(VmState::Continue);
        };
        if deadline.at.get().is_some_and(|at| Instant::now() > at) {
            deadline.hit.set(true);
            return Err(mlua::Error::runtime(OUT_OF_TIME));
        }
        Ok(VmState::Continue)
    });
    if let Some(music) = music {
        lua.set_app_data(music);
    }
    globals::define(&lua)?;
    lua.sandbox(true)?;
    Ok(lua)
}

/// Runs `call` with a time limit. A call that runs out of time answers
/// `Err(None)`.
pub(super) fn within<T>(
    lua: &Lua,
    time: Duration,
    call: impl FnOnce() -> mlua::Result<T>,
) -> Result<T, Option<mlua::Error>> {
    if let Some(deadline) = lua.app_data_ref::<Deadline>() {
        deadline.at.set(Some(Instant::now() + time));
        deadline.hit.set(false);
    }
    let out = call();
    let hit = lua.app_data_ref::<Deadline>().is_some_and(|d| {
        d.at.set(None);
        d.hit.get()
    });
    match out {
        Ok(v) => Ok(v),
        Err(_) if hit => Err(None),
        Err(e) => Err(Some(e)),
    }
}

/// Runs the bytecode, and answers the table that the script returns.
pub(super) fn run(lua: &Lua, bytecode: &[u8], time: Duration) -> Result<Table, LoadError> {
    within(lua, time, || {
        lua.load(bytecode)
            .set_mode(ChunkMode::Binary)
            .set_name("=effect")
            .eval::<Table>()
    })
    .map_err(|e| LoadError::Run(e.map_or_else(|| OUT_OF_TIME.to_owned(), |e| e.to_string())))
}
