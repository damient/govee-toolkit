//! The globals that the host gives a script: the colors, the palette of the
//! layer and the reads of the music. A color is a table `{ r, g, b }`,
//! linear RGB 0 to 1.

use std::sync::Arc;

use mlua::{Lua, Table};

use crate::stage::fx::{self, Palette, Rgb};
use crate::stage::music::Music;

fn music(lua: &Lua) -> Option<Arc<Music>> {
    lua.app_data_ref::<Arc<Music>>().map(|m| Arc::clone(&m))
}

/// A list of records, each made by `row`, in a new table.
fn list<T>(
    lua: &Lua,
    items: &[T],
    row: impl Fn(&Table, &T) -> mlua::Result<()>,
) -> mlua::Result<Table> {
    let out = lua.create_table_with_capacity(items.len(), 0)?;
    for item in items {
        let t = lua.create_table_with_capacity(0, 5)?;
        row(&t, item)?;
        out.raw_push(t)?;
    }
    Ok(out)
}

pub(super) fn define(lua: &Lua) -> mlua::Result<()> {
    let g = lua.globals();
    // `require` of mlua reads files, and `print` writes to the output of the
    // server.
    g.set("require", mlua::Value::Nil)?;
    g.set("print", mlua::Value::Nil)?;
    g.set(
        "hsv",
        lua.create_function(|_, (h, s, v): (f32, f32, f32)| Ok(fx::hsv(h, s, v)))?,
    )?;
    g.set(
        "mix",
        lua.create_function(|_, (a, b, k): (Rgb, Rgb, f32)| Ok(fx::mix(a, b, k)))?,
    )?;
    g.set(
        "scale",
        lua.create_function(|_, (c, k): (Rgb, f32)| Ok(fx::scale(c, k)))?,
    )?;
    g.set("hex", lua.create_function(|_, s: String| Ok(fx::hex(&s)))?)?;
    g.set(
        "pitch_hue",
        lua.create_function(|_, pc: u32| Ok(fx::pitch_hue(pc)))?,
    )?;
    g.set(
        "to_linear",
        lua.create_function(|_, c: f32| Ok(fx::to_linear(c)))?,
    )?;
    g.set(
        "palette",
        lua.create_function(|lua, x: f32| {
            Ok(lua
                .app_data_ref::<Palette>()
                .map_or([0.0; 3], |p| p.sample(x)))
        })?,
    )?;
    g.set(
        "events",
        lua.create_function(|lua, (kind, t0, t1): (String, f64, f64)| {
            let mut out = Vec::new();
            if let Some(m) = music(lua) {
                m.events(&kind, t0, t1, &mut out);
            }
            list(lua, &out, |t, e| {
                t.raw_set("t", e.t)?;
                t.raw_set("strength", e.strength)?;
                t.raw_set("index", e.index)
            })
        })?,
    )?;
    g.set(
        "notes",
        lua.create_function(|lua, (stem, t0, t1): (String, f64, f64)| {
            let mut out = Vec::new();
            if let Some(m) = music(lua) {
                m.notes(&stem, t0, t1, &mut out);
            }
            list(lua, &out, |t, n| {
                t.raw_set("t0", n.t0)?;
                t.raw_set("t1", n.t1)?;
                t.raw_set("midi", n.midi)?;
                t.raw_set("amplitude", n.amplitude)
            })
        })?,
    )?;
    g.set(
        "words",
        lua.create_function(|lua, (pattern, t0, t1): (String, f64, f64)| {
            let mut out = Vec::new();
            if let Some(m) = music(lua) {
                m.words(&pattern, t0, t1, &mut out);
            }
            list(lua, &out, |t, w| {
                t.raw_set("t0", w.t0)?;
                t.raw_set("t1", w.t1)?;
                t.raw_set("sung", w.end)?;
                t.raw_set("p", w.p)?;
                t.raw_set("index", w.index)
            })
        })?,
    )?;
    Ok(())
}
