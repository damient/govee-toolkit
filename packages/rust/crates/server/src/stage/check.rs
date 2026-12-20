//! The checks of the files of Stage, before a write and at a load. Each
//! check answers the first problem only.

use std::collections::HashSet;
use std::fmt;

use crate::stage::files::{AUDIO_EXTENSIONS, ObjectKind, Stage, StagesFile, Track};
use crate::stage::fx::{color, is_id};
use crate::stage::scene::{LayerPalette, LightSettings, PaletteEntry, Scene, Zones};

/// A problem in a file, at a path in it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Problem {
    /// For example `layers[3].fade`.
    pub path: String,
    /// What is wrong.
    pub message: String,
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.path, self.message)
    }
}

impl std::error::Error for Problem {}

/// The shortest scene with no track, in seconds.
pub const DURATION_MIN: f64 = 1.0;
/// The longest scene with no track, in seconds.
pub const DURATION_MAX: f64 = 86_400.0;

pub(super) fn fail<T>(path: impl Into<String>, message: impl Into<String>) -> Result<T, Problem> {
    Err(Problem {
        path: path.into(),
        message: message.into(),
    })
}

fn at_least(path: &str, x: f64, lo: f64) -> Result<(), Problem> {
    if x.is_finite() && x >= lo {
        Ok(())
    } else {
        fail(path, format!("must be {lo} or more"))
    }
}

/// The field of view of a camera or a lens, in degrees.
const FOV: (f64, f64) = (10.0, 150.0);

pub(super) fn inside(path: &str, x: f64, lo: f64, hi: f64) -> Result<(), Problem> {
    if x.is_finite() && (lo..=hi).contains(&x) {
        Ok(())
    } else {
        fail(path, format!("must be {lo} to {hi}"))
    }
}

fn stops(path: &str, stops: &[String]) -> Result<(), Problem> {
    if stops.is_empty() {
        return fail(path, "needs one stop at least");
    }
    for (i, s) in stops.iter().enumerate() {
        if color(s).is_none() {
            return fail(format!("{path}[{i}]"), "must be #rrggbb");
        }
    }
    Ok(())
}

fn light(id: &str, l: &LightSettings) -> Result<(), Problem> {
    let p = |k: &str| format!("lights.{id}.{k}");
    for (k, v) in [
        ("gain", l.gain),
        ("attack", l.attack),
        ("release", l.release),
    ] {
        if let Some(v) = v {
            at_least(&p(k), v, 0.0)?;
        }
    }
    if let Some(z) = l.zoom
        && !(z.is_finite() && z > 0.0)
    {
        return fail(p("zoom"), "must be above 0");
    }
    if let Some(b) = l.brightness
        && !(1..=100).contains(&b)
    {
        return fail(p("brightness"), "must be 1 to 100");
    }
    if let Some(r) = l.rate_hz
        && !(r.is_finite() && r > 0.0)
    {
        return fail(p("rate_hz"), "must be above 0");
    }
    match &l.zones {
        Some(Zones::Count(0)) => return fail(p("zones"), "must be 1 or more"),
        Some(Zones::Steps(s)) if s.is_empty() || s.iter().any(|z| z.zones == 0) => {
            return fail(p("zones"), "each step needs 1 zone or more");
        }
        _ => {}
    }
    Ok(())
}

fn timeline(path: &str, list: &[PaletteEntry]) -> Result<(), Problem> {
    if list.is_empty() {
        return fail(path, "needs one palette at least");
    }
    for (i, p) in list.iter().enumerate() {
        at_least(&format!("{path}[{i}].from"), p.from, 0.0)?;
        at_least(&format!("{path}[{i}].fade"), p.fade, 0.0)?;
        stops(&format!("{path}[{i}].stops"), &p.stops)?;
    }
    Ok(())
}

impl Scene {
    /// Leaves the parameters of the layers to the engine.
    ///
    /// # Errors
    /// The first [`Problem`] only.
    pub fn check(&self) -> Result<(), Problem> {
        if self.version != 1 {
            return fail("version", "must be 1");
        }
        if self.room.trim().is_empty() {
            return fail("room", "must name a room");
        }
        if let Some(d) = self.duration {
            inside("duration", d, DURATION_MIN, DURATION_MAX)?;
        }
        if !self.offset_ms.is_finite() {
            return fail("offset_ms", "must be a number");
        }
        let master = self.master();
        at_least("master.gain", master.gain, 0.0)?;
        if !(master.gamma.is_finite() && master.gamma > 0.0) {
            return fail("master.gamma", "must be above 0");
        }
        at_least("master.attack", master.attack, 0.0)?;
        at_least("master.release", master.release, 0.0)?;
        inside("bulbs.lead", self.bulbs().lead, 0.0, 1.0)?;
        if let Some(palettes) = &self.palettes {
            timeline("palettes", palettes)?;
        }
        for (id, l) in &self.lights {
            light(id, l)?;
        }
        for (id, l) in &self.lenses {
            inside(&format!("lenses.{id}.fov"), l.fov, FOV.0, FOV.1)?;
        }
        let mut rows = HashSet::new();
        for (i, r) in self.rows.iter().enumerate() {
            if r.id.is_empty() || !rows.insert(r.id.as_str()) {
                return fail(format!("rows[{i}].id"), "must be unique and not empty");
            }
        }
        let mut ids = HashSet::new();
        for (i, l) in self.layers.iter().enumerate() {
            let p = |k: &str| format!("layers[{i}].{k}");
            if l.id.is_empty() || !ids.insert(l.id.as_str()) {
                return fail(p("id"), "must be unique and not empty");
            }
            if !rows.is_empty() && !rows.contains(l.row.as_str()) {
                return fail(p("row"), "must name a row of rows");
            }
            let named = l.effect_ref().is_some_and(|(m, e)| is_id(m) && is_id(e));
            if !(named || l.effect.is_empty()) {
                return fail(p("effect"), "must be <module id>/<effect id> or empty");
            }
            at_least(&p("from"), l.from, 0.0)?;
            if let Some(to) = l.to
                && !(to.is_finite() && to >= l.from)
            {
                return fail(p("to"), "must not be before from");
            }
            let (fade_in, fade_out) = l.fade.pair();
            at_least(&p("fade"), fade_in, 0.0)?;
            at_least(&p("fade"), fade_out, 0.0)?;
            inside(&p("opacity"), l.opacity, 0.0, 1.0)?;
            match &l.palette {
                Some(LayerPalette::Stops(s)) => stops(&p("palette"), s)?,
                Some(LayerPalette::Timeline(t)) => timeline(&p("palette"), t)?,
                None => {}
            }
            if let Some(m) = &l.modulate {
                for (k, v) in [
                    ("floor", m.floor),
                    ("gain", m.gain),
                    ("attack", m.attack),
                    ("release", m.release),
                ] {
                    at_least(&p(&format!("mod.{k}")), v, 0.0)?;
                }
            }
            if let Some(d) = &l.duck {
                inside(&p("duck.depth"), d.depth, 0.0, 1.0)?;
                at_least(&p("duck.release"), d.release, 0.0)?;
            }
        }
        super::cue::check(self, &rows)
    }
}

impl Track {
    /// Checks the track file.
    ///
    /// # Errors
    /// The first [`Problem`] only.
    pub fn check(&self) -> Result<(), Problem> {
        if self.version != 1 {
            return fail("version", "must be 1");
        }
        let ext = self.audio.strip_prefix("audio.");
        if !ext.is_some_and(|e| AUDIO_EXTENSIONS.contains(&e)) {
            return fail(
                "audio",
                "must be audio.<ext>, with mp3, wav, flac, ogg or m4a",
            );
        }
        if !(self.duration.is_finite() && self.duration > 0.0) {
            return fail("duration", "must be above 0");
        }
        Ok(())
    }
}

impl Stage {
    /// Checks the layout of one room.
    ///
    /// # Errors
    /// The first [`Problem`] only.
    pub fn check(&self) -> Result<(), Problem> {
        if self.room.trim().is_empty() {
            return fail("room", "must name a room");
        }
        if self.size.iter().any(|x| !(x.is_finite() && *x > 0.0)) {
            return fail("size", "each side must be above 0");
        }
        let finite = |v: &[f64; 3]| v.iter().all(|x| x.is_finite());
        let mut objects = HashSet::new();
        for (i, o) in self.objects.iter().enumerate() {
            if o.id.is_empty() || !objects.insert(o.id.as_str()) {
                return fail(format!("objects[{i}].id"), "must be unique and not empty");
            }
            if !finite(&o.position)
                || o.size.iter().any(|x| !(x.is_finite() && *x >= 0.0))
                || o.facing.as_ref().is_some_and(|f| !finite(f))
            {
                return fail(format!("objects[{i}]"), "position and size must be numbers");
            }
            if o.levels.is_some_and(|n| !(1..=20).contains(&n)) {
                return fail(format!("objects[{i}].levels"), "must be 1 to 20");
            }
            let thinner = o.size[0].min(o.size[1]) / 2.0;
            if o.wall
                .is_some_and(|w| !(w.is_finite() && w > 0.0 && w < thinner))
            {
                return fail(
                    format!("objects[{i}].wall"),
                    "must be above 0 and below half the thinner side",
                );
            }
            if o.trunk
                .is_some_and(|h| !(h.is_finite() && (0.0..=o.size[2]).contains(&h)))
            {
                return fail(format!("objects[{i}].trunk"), "must be 0 to the height");
            }
            if let Some(f) = o.fov {
                inside(&format!("objects[{i}].fov"), f, FOV.0, FOV.1)?;
            }
        }
        let screens = self.objects.iter().filter(|o| o.kind == ObjectKind::Screen);
        if screens.count() > 1 {
            return fail("objects", "must hold one screen at most");
        }
        let mut devices = HashSet::new();
        for (i, l) in self.lights.iter().enumerate() {
            let p = |k: &str| format!("lights[{i}].{k}");
            if l.device.is_empty() || !devices.insert(l.device.as_str()) {
                return fail(p("device"), "must be unique and not empty");
            }
            match (&l.position, &l.path) {
                (None, None) => return fail(p("position"), "needs a position or a path"),
                (_, Some(path)) if path.len() < 2 || !path.iter().all(finite) => {
                    return fail(p("path"), "needs 2 joints at least");
                }
                (Some(pos), _) if !finite(pos) => return fail(p("position"), "must be numbers"),
                _ => {}
            }
            if let Some(facings) = &l.facings {
                let joints = l.path.as_ref().map_or(0, Vec::len);
                if facings.len() != joints
                    || facings
                        .iter()
                        .any(|v| !finite(v) || v.iter().all(|x| *x == 0.0))
                {
                    return fail(
                        p("facings"),
                        "needs one vector that is not 0 per joint of the path",
                    );
                }
            }
            if let Some(along) = &l.along {
                let joints = l.path.as_ref().map_or(0, Vec::len);
                let inside = along.iter().all(|t| (0.0..=1.0).contains(t));
                if along.len() != joints
                    || !inside
                    || along.windows(2).any(|w| w.first() > w.last())
                {
                    return fail(
                        p("along"),
                        "needs one place from 0 to 1 per joint of the path, in order",
                    );
                }
            }
            for (k, v) in [("up", l.up), ("facing", l.facing)] {
                if let Some(v) = v
                    && (!finite(&v) || v.iter().all(|x| *x == 0.0))
                {
                    return fail(p(k), "must be a vector that is not 0");
                }
            }
        }
        Ok(())
    }
}

impl StagesFile {
    /// Checks every layout, and that a room has one layout at most.
    ///
    /// # Errors
    /// The first [`Problem`] only.
    pub fn check(&self) -> Result<(), Problem> {
        let mut rooms = HashSet::new();
        for (i, s) in self.stages.iter().enumerate() {
            s.check().map_err(|e| Problem {
                path: format!("stages[{i}].{}", e.path),
                ..e
            })?;
            if !rooms.insert(s.room.as_str()) {
                return fail(format!("stages[{i}].room"), "has a layout already");
            }
        }
        Ok(())
    }
}
