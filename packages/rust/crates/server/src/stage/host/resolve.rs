//! The globals that resolve the raw value of an `event` or a `light`
//! parameter: `events`, `thinner` and `origin`. `docs/stage.md`, "Globals".

use std::collections::HashMap;
use std::sync::Arc;

use mlua::{Lua, Table, Value};

use super::globals::{list, music};
use crate::stage::fx::{Context, Event};

/// The points that `origin` reads: the center of each light, before `zoom`,
/// the center of the room, and `cycle` of the scene.
#[derive(Debug, Default)]
pub(crate) struct Room {
    centers: HashMap<String, [f64; 3]>,
    center: [f64; 3],
    cycle: Vec<String>,
}

impl Room {
    pub(crate) fn new(ctx: &Context) -> Self {
        Self {
            centers: ctx
                .lights
                .iter()
                .map(|l| (l.id.clone(), l.center))
                .collect(),
            center: ctx.bounds.center,
            cycle: ctx.cycle.clone(),
        }
    }

    /// The point of `name`: a device id or `center`. Any other name is the
    /// center of the room.
    fn point(&self, name: &str) -> [f64; 3] {
        self.centers.get(name).copied().unwrap_or(self.center)
    }
}

type WordKey = (String, Vec<[u64; 2]>);

/// The events of each `{ words, add }` value of this layer, built once.
#[derive(Debug, Default)]
struct Words(HashMap<WordKey, Arc<[f64]>>);

/// A script that makes a new value each frame fills no more than this.
const WORD_CACHE: usize = 16;

fn period(lua: &Lua) -> f64 {
    music(lua).map_or(0.0, |m| m.info().period)
}

fn number(v: &Value) -> Option<f64> {
    match v {
        Value::Number(n) => Some(*n),
        #[allow(clippy::cast_precision_loss)]
        Value::Integer(n) => Some(*n as f64),
        _ => None,
    }
}

/// The events of `[[t, strength], ...]` in `(t0, t1]`. A missing strength
/// is 1, and `index` is the place in the list, from 0.
fn listed(table: &Table, t0: f64, t1: f64) -> mlua::Result<Vec<Event>> {
    let mut out = Vec::new();
    for (i, entry) in table.sequence_values::<Table>().enumerate() {
        let entry = entry?;
        let t = number(&entry.raw_get(1)?).unwrap_or(f64::NAN);
        if t > t0 && t <= t1 {
            #[allow(clippy::cast_possible_truncation)]
            let strength = number(&entry.raw_get(2)?).unwrap_or(1.0) as f32;
            out.push(Event {
                t,
                strength,
                index: u32::try_from(i).unwrap_or(u32::MAX),
            });
        }
    }
    Ok(out)
}

/// The starts of the words of `{ words, add }`: each word that matches
/// `words`, then each `[t0, end]` of `add`, by start.
fn starts(lua: &Lua, table: &Table) -> mlua::Result<Arc<[f64]>> {
    let pattern: Option<String> = table.get("words")?;
    let pattern = pattern.unwrap_or_default();
    let mut add = Vec::new();
    if let Some(spans) = table.get::<Option<Table>>("add")? {
        for span in spans.sequence_values::<Table>() {
            let span = span?;
            let a = number(&span.raw_get(1)?).unwrap_or(f64::NAN);
            let b = number(&span.raw_get(2)?).unwrap_or(f64::NAN);
            add.push([a, b]);
        }
    }
    let key = (pattern, add.iter().map(|s| s.map(f64::to_bits)).collect());
    if let Some(hit) = lua
        .app_data_ref::<Words>()
        .and_then(|w| w.0.get(&key).cloned())
    {
        return Ok(hit);
    }
    let spans = music(lua)
        .map(|m| m.word_spans(&key.0, &add))
        .unwrap_or_default();
    let starts: Arc<[f64]> = spans.iter().map(|s| s.0).collect();
    if let Some(mut words) = lua.app_data_mut::<Words>() {
        if words.0.len() >= WORD_CACHE {
            words.0.clear();
        }
        words.0.insert(key, Arc::clone(&starts));
    }
    Ok(starts)
}

/// The events of an `event` value in `(t0, t1]`.
fn events(lua: &Lua, on: &Value, t0: f64, t1: f64) -> mlua::Result<Vec<Event>> {
    match on {
        Value::String(kind) => {
            let mut out = Vec::new();
            if let Some(m) = music(lua) {
                m.events(&kind.to_str()?, t0, t1, &mut out);
            }
            Ok(out)
        }
        Value::Table(t) if t.raw_len() > 0 => listed(t, t0, t1),
        Value::Table(t) => {
            let starts = starts(lua, t)?;
            let first = starts.partition_point(|s| *s <= t0);
            Ok(starts
                .iter()
                .enumerate()
                .skip(first)
                .take_while(|(_, s)| **s <= t1)
                .map(|(i, s)| Event {
                    t: *s,
                    strength: 1.0,
                    index: u32::try_from(i).unwrap_or(u32::MAX),
                })
                .collect())
        }
        _ => Err(mlua::Error::runtime(
            "events takes an event kind, [[t, strength], ...] or { words, add }",
        )),
    }
}

/// The time between two kept events: seconds, `beat` (0.9 period) or `bar`
/// (3.6 period). `nil` keeps every event.
fn gap(lua: &Lua, gap: &Value) -> mlua::Result<f64> {
    if let Some(s) = number(gap) {
        return Ok(s);
    }
    let fail = || mlua::Error::runtime("gap must be seconds, beat or bar");
    match gap {
        Value::Nil => Ok(0.0),
        Value::String(s) => match s.to_str()?.trim() {
            "" => Ok(0.0),
            "beat" => Ok(period(lua) * 0.9),
            "bar" => Ok(period(lua) * 3.6),
            text => text
                .parse::<f64>()
                .ok()
                .filter(|x| x.is_finite())
                .ok_or_else(fail),
        },
        _ => Err(fail()),
    }
}

/// The point of a `light` value. `cycle` and `nil` walk `cycle` of the scene
/// with `n`, which counts from 0.
fn origin(room: &Room, spec: &Value, n: i64) -> mlua::Result<[f64; 3]> {
    let walk = |names: &[String]| {
        let len = i64::try_from(names.len()).unwrap_or(i64::MAX);
        usize::try_from(n.rem_euclid(len.max(1)))
            .ok()
            .and_then(|i| names.get(i))
            .map_or(room.center, |name| room.point(name))
    };
    match spec {
        Value::Nil => Ok(walk(&room.cycle)),
        Value::String(s) => {
            let name = s.to_str()?;
            Ok(if &*name == "cycle" {
                walk(&room.cycle)
            } else {
                room.point(&name)
            })
        }
        Value::Table(t) => {
            let mut p = [0.0; 3];
            for (i, c) in p.iter_mut().enumerate() {
                *c = number(&t.raw_get(i + 1)?)
                    .ok_or_else(|| mlua::Error::runtime("origin takes [x, y, z]"))?;
            }
            Ok(p)
        }
        _ => Err(mlua::Error::runtime(
            "origin takes a device id, center, cycle or [x, y, z]",
        )),
    }
}

pub(super) fn define(lua: &Lua) -> mlua::Result<()> {
    lua.set_app_data(Words::default());
    let g = lua.globals();
    g.set(
        "events",
        lua.create_function(|lua, (on, t0, t1): (Value, f64, f64)| {
            let out = events(lua, &on, t0, t1)?;
            list(lua, &out, |t, e| {
                t.raw_set("t", e.t)?;
                t.raw_set("strength", e.strength)?;
                t.raw_set("index", e.index)
            })
        })?,
    )?;
    g.set(
        "thinner",
        lua.create_function(|lua, value: Value| {
            let gap = gap(lua, &value)?;
            let mut last = f64::NEG_INFINITY;
            lua.create_function_mut(move |_, e: Value| {
                let t = match &e {
                    Value::Table(t) => number(&t.raw_get("t")?),
                    other => number(other),
                }
                .ok_or_else(|| mlua::Error::runtime("keep takes an event or a time"))?;
                if t - last < gap {
                    return Ok(false);
                }
                last = t;
                Ok(true)
            })
        })?,
    )?;
    g.set(
        "origin",
        lua.create_function(|lua, (spec, n): (Value, Option<i64>)| {
            let p = match lua.app_data_ref::<Room>() {
                Some(room) => origin(&room, &spec, n.unwrap_or(0))?,
                None => origin(&Room::default(), &spec, n.unwrap_or(0))?,
            };
            let t = lua.create_table_with_capacity(0, 3)?;
            t.raw_set("x", p[0])?;
            t.raw_set("y", p[1])?;
            t.raw_set("z", p[2])?;
            Ok(t)
        })?,
    )?;
    Ok(())
}

#[cfg(test)]
mod tests;
