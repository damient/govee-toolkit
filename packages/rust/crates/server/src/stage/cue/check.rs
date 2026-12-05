//! The checks of the mode of a scene: what a `cues` scene and a `stream`
//! scene must not give, and each cue.

use std::collections::HashSet;

use crate::stage::check::{Problem, fail, inside};
use crate::stage::scene::{LightSettings, Mode, Scene};

/// `rows` holds the row ids of the scene.
pub(crate) fn check(scene: &Scene, rows: &HashSet<&str>) -> Result<(), Problem> {
    match scene.mode {
        Mode::Stream => stream(scene),
        Mode::Cues => cues(scene, rows),
    }
}

fn stream(scene: &Scene) -> Result<(), Problem> {
    if !scene.cues.is_empty() {
        return fail("cues", "a stream scene gives no cue");
    }
    for (id, light) in &scene.lights {
        if light.lead.is_some() {
            return fail(format!("lights.{id}.lead"), "a stream scene gives no lead");
        }
    }
    Ok(())
}

fn cues(scene: &Scene, rows: &HashSet<&str>) -> Result<(), Problem> {
    if !scene.layers.is_empty() {
        return fail("layers", "a cues scene gives no layer");
    }
    for (key, given) in [
        ("master", scene.master.is_some()),
        ("bulbs", scene.bulbs.is_some()),
        ("palettes", scene.palettes.is_some()),
        ("cycle", scene.cycle.is_some()),
    ] {
        if given {
            return fail(key, "a cues scene does not give it");
        }
    }
    for (id, light) in &scene.lights {
        let lead = LightSettings {
            lead: light.lead,
            ..LightSettings::default()
        };
        if *light != lead {
            return fail(format!("lights.{id}"), "a cues scene gives `lead` alone");
        }
        if let Some(lead) = light.lead {
            inside(&format!("lights.{id}.lead"), lead, 0.0, 1.0)?;
        }
    }
    let end = scene.duration.unwrap_or(f64::INFINITY);
    let mut ids = HashSet::new();
    for (i, cue) in scene.cues.iter().enumerate() {
        let p = |k: &str| format!("cues[{i}].{k}");
        if cue.id.is_empty() || !ids.insert(cue.id.as_str()) {
            return fail(p("id"), "must be unique and not empty");
        }
        if !rows.is_empty() && !rows.contains(cue.row.as_str()) {
            return fail(p("row"), "must name a row of rows");
        }
        if !(cue.at.is_finite() && cue.at >= 0.0 && cue.at <= end) {
            return fail(p("at"), "must be from 0 to the duration");
        }
        if cue.only.as_ref().is_some_and(Vec::is_empty) {
            return fail(p("only"), "must name a light, or be left out");
        }
        if cue.set.is_empty() {
            return fail(p("set"), "must give one value at least");
        }
        if let Some(refusal) = cue.set.refusal() {
            return fail(p("set"), refusal);
        }
        if cue.set.looks() > 1 {
            return fail(
                p("set"),
                "gives one of color, color_temp, segment, scene and draw at most",
            );
        }
    }
    Ok(())
}
