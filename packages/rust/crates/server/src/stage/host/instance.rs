//! One instance of an effect: its own virtual machine, for one layer.
//!
//! One machine per layer keeps a fault in one layer away from the others.

use std::sync::Arc;

use mlua::{Function, Lua, LuaSerdeExt, MultiValue, Table, Value};
use serde_json::{Map, Value as Json};

use super::{EffectModule, Limits, resolve, vm};
use crate::stage::fx::{Band, Context, FrameState, Grid, Palette, Pixel};
use crate::stage::music::Music;

/// Why an instance stopped.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum FxError {
    /// `create` raised an error, with its text.
    Create(String),
    /// The call ran out of time.
    Budget,
    /// The script raised an error, or answered a wrong value.
    Error(String),
}

pub(crate) struct Fx {
    lua: Lua,
    state: Value,
    ctx: Value,
    frame: Option<Function>,
    pixel: Function,
    frame_table: Table,
    /// The tables under `frame_table`, filled again at each frame.
    parts: Parts,
    pixels: Vec<Table>,
    limits: Limits,
}

impl std::fmt::Debug for Fx {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Fx")
            .field("pixels", &self.pixels.len())
            .finish_non_exhaustive()
    }
}

/// The first line of an error of Luau, without its traceback.
fn text(e: &mlua::Error) -> String {
    let full = match e {
        mlua::Error::CallbackError { cause, .. } => return text(cause),
        mlua::Error::RuntimeError(m) => m.clone(),
        other => other.to_string(),
    };
    full.lines().next().unwrap_or_default().to_owned()
}

fn fault(e: Option<mlua::Error>) -> FxError {
    e.map_or(FxError::Budget, |e| FxError::Error(text(&e)))
}

fn pixel(lua: &Lua, p: &Pixel) -> mlua::Result<Table> {
    let t = lua.create_table_with_capacity(0, 11)?;
    t.raw_set("x", p.pos[0])?;
    t.raw_set("y", p.pos[1])?;
    t.raw_set("z", p.pos[2])?;
    t.raw_set("u", p.u)?;
    t.raw_set("h", p.h)?;
    t.raw_set("angle", p.angle)?;
    t.raw_set("ring", p.ring)?;
    t.raw_set("col", p.col)?;
    t.raw_set("kind", p.kind.name())?;
    t.raw_set("light", p.light + 1)?;
    t.raw_set("seed", p.seed)?;
    t.set_readonly(true);
    Ok(t)
}

#[derive(Debug)]
struct Parts {
    bands: Table,
    beat: Table,
    bar: Table,
    chroma: Table,
    spectrum: Table,
}

impl Parts {
    fn new(lua: &Lua) -> mlua::Result<Self> {
        Ok(Self {
            bands: lua.create_table_with_capacity(0, Band::ALL.len())?,
            beat: lua.create_table_with_capacity(0, 3)?,
            bar: lua.create_table_with_capacity(0, 3)?,
            chroma: lua.create_table_with_capacity(12, 0)?,
            spectrum: lua.create_table()?,
        })
    }
}

fn grid(t: &Table, g: Grid) -> mlua::Result<()> {
    t.raw_set("index", g.index)?;
    t.raw_set("phase", g.phase)?;
    t.raw_set("total", g.total)
}

/// Writes `values` at 1 to n, and clears the entries after them.
fn sequence(t: &Table, values: &[f32]) -> mlua::Result<()> {
    for (i, v) in values.iter().enumerate() {
        t.raw_set(i + 1, *v)?;
    }
    for i in values.len() + 1..=t.raw_len() {
        t.raw_set(i, Value::Nil)?;
    }
    Ok(())
}

/// Reads the answer of `pixel`: nil, a table `{ r, g, b }`, or 3 numbers.
fn color(ret: &MultiValue) -> Result<Option<[f32; 3]>, String> {
    #[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
    let number = |v: Option<Value>| match v {
        Some(Value::Number(n)) => Some(n as f32),
        Some(Value::Integer(n)) => Some(n as f32),
        _ => None,
    };
    let three: [Option<Value>; 3] = match ret.front() {
        None | Some(Value::Nil) => return Ok(None),
        Some(Value::Table(table)) => [1, 2, 3].map(|i| table.raw_get(i).ok()),
        Some(_) => [0, 1, 2].map(|i| ret.get(i).cloned()),
    };
    match three.map(number) {
        [Some(red), Some(green), Some(blue)] => Ok(Some([red, green, blue])),
        _ => Err("pixel must answer { r, g, b }, 3 numbers or nil".to_owned()),
    }
}

impl Fx {
    /// Runs the script in a new machine and creates the effect at index
    /// `effect` of its manifest for these pixels.
    pub(crate) fn new(
        module: &EffectModule,
        music: Arc<Music>,
        effect: usize,
        params: &Map<String, Json>,
        ctx: &Context,
        pixels: &[Pixel],
    ) -> Result<Self, FxError> {
        let limits = module.limits;
        let error = |e: &dyn std::fmt::Display| FxError::Error(e.to_string());
        let lua = vm::new(limits, Some(music)).map_err(|e| error(&e))?;
        lua.set_app_data(Palette::default());
        lua.set_app_data(resolve::Room::new(ctx));
        let table = vm::run(&lua, &module.bytecode, limits.create).map_err(|e| error(&e))?;
        let effects: Table = table.get("effects").map_err(|e| error(&e))?;
        let fx: Table = effects.get(effect + 1).map_err(|e| error(&e))?;
        let pixel_fn: Function = fx.get("pixel").map_err(|e| error(&e))?;
        let frame: Option<Function> = fx.get("frame").map_err(|e| error(&e))?;
        let create: Option<Function> = fx.get("create").map_err(|e| error(&e))?;
        let options = mlua::serde::ser::Options::new()
            .serialize_none_to_null(false)
            .serialize_unit_to_null(false);
        let params = lua.to_value_with(params, options).map_err(|e| error(&e))?;
        let ctx = lua.to_value_with(ctx, options).map_err(|e| error(&e))?;
        let tables = pixels
            .iter()
            .map(|p| pixel(&lua, p))
            .collect::<mlua::Result<Vec<_>>>()
            .map_err(|e| error(&e))?;
        let list = lua
            .create_sequence_from(tables.iter().cloned())
            .map_err(|e| error(&e))?;
        let state = match create {
            Some(create) => vm::within(&lua, limits.create, || {
                create.call::<Value>((params.clone(), ctx.clone(), list))
            })
            .map_err(|e| e.map_or(FxError::Budget, |e| FxError::Create(text(&e))))?,
            None => params,
        };
        let frame_table = lua.create_table().map_err(|e| error(&e))?;
        let parts = Parts::new(&lua).map_err(|e| error(&e))?;
        Ok(Self {
            lua,
            state,
            ctx,
            frame,
            pixel: pixel_fn,
            frame_table,
            parts,
            pixels: tables,
            limits,
        })
    }

    fn fill(&self, s: &FrameState) -> mlua::Result<()> {
        let f = &self.frame_table;
        f.raw_set("t", s.t)?;
        f.raw_set("dt", s.dt)?;
        f.raw_set("period", s.period)?;
        f.raw_set("tempo", s.tempo)?;
        let p = &self.parts;
        for (b, v) in Band::ALL.iter().zip(s.bands.0) {
            p.bands.raw_set(b.name(), v)?;
        }
        grid(&p.beat, s.beat)?;
        grid(&p.bar, s.bar)?;
        sequence(&p.chroma, &s.chroma)?;
        sequence(&p.spectrum, &s.spectrum)?;
        f.raw_set("bands", &p.bands)?;
        f.raw_set("beat", &p.beat)?;
        f.raw_set("bar", &p.bar)?;
        f.raw_set("chroma", &p.chroma)?;
        f.raw_set("spectrum", &p.spectrum)
    }

    /// Runs one frame. Fills `out` with `r, g, b, w` per pixel, `w` 0 for a
    /// pixel that the effect leaves, and returns the alpha of the effect.
    pub(crate) fn frame(&mut self, state: &FrameState, out: &mut Vec<f32>) -> Result<f32, FxError> {
        if let Some(mut palette) = self.lua.app_data_mut::<Palette>() {
            palette.update(&state.palette);
        }
        self.fill(state).map_err(|e| FxError::Error(text(&e)))?;
        out.clear();
        let lua = &self.lua;
        vm::within(lua, self.limits.frame, || {
            let alpha = match &self.frame {
                Some(frame) => {
                    frame.call::<Option<f32>>((&self.state, &self.frame_table, &self.ctx))?
                }
                None => None,
            }
            .unwrap_or(1.0);
            if alpha.is_nan() || alpha <= 0.0 {
                return Ok(0.0);
            }
            for px in &self.pixels {
                let ret: MultiValue =
                    self.pixel
                        .call((&self.state, px, &self.frame_table, &self.ctx))?;
                match color(&ret).map_err(mlua::Error::runtime)? {
                    Some([r, g, b]) => out.extend([r, g, b, 1.0]),
                    None => out.extend([0.0; 4]),
                }
            }
            Ok(alpha)
        })
        .map_err(fault)
    }
}
