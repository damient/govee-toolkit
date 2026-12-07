//! `live.json` and `/api/live`. A grid of Live holds pads, and each pad
//! names a basic scene, a Stage scene, a track or an action. Studio plays a
//! pad: the server keeps the grids, so every client shows the same ones.

use axum::Json;
use axum::response::{IntoResponse, Response};
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::store::{Checked, Entry, JsonStore, Listed, read_list, version};
use crate::work::is_id;

pub(crate) const VERSION: &str = "0.1.0";
const GRIDS: usize = 64;
/// The most columns and the most rows of a grid.
const SIDE: u8 = 8;
/// The longest id of a basic scene.
const SCENE_MAX: usize = 128;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Live {
    version: String,
    grids: Vec<Grid>,
}

impl Default for Live {
    fn default() -> Self {
        Self {
            version: VERSION.to_owned(),
            grids: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Grid {
    #[serde(default)]
    id: String,
    name: String,
    columns: u8,
    rows: u8,
    #[serde(default)]
    pads: Vec<Pad>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Kind {
    /// `scene` is the id of a basic scene.
    Basic,
    /// `scene` is the id of a Stage scene, of the track `track` or of no track.
    Stage,
    /// `track` plays alone.
    Track,
    /// `action` applies to every light or to the player.
    Action,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Action {
    /// Turn every light on.
    On,
    /// Turn every light off.
    Off,
    /// Pause the player.
    Pause,
    /// Stop the player.
    Stop,
}

/// A pad does not check that its scene or its track exists: Studio shows a
/// pad whose item is gone as missing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Pad {
    /// The cell, row by row from the top left: `row * columns + column`.
    at: u16,
    kind: Kind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    scene: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    track: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    action: Option<Action>,
}

impl Checked for Live {
    fn checked(self) -> Result<Self, String> {
        version(&self.version, VERSION, "Live grids")?;
        Ok(Self {
            grids: read_list(self.grids)?,
            ..Self::default()
        })
    }
}

impl Listed for Live {
    type Entry = Grid;
    const AREA: &'static str = "live";

    fn entries(&mut self) -> &mut Vec<Grid> {
        &mut self.grids
    }

    fn answer(&self) -> Response {
        Json(json!({ "grids": self.grids })).into_response()
    }
}

impl Entry for Grid {
    const PREFIX: &'static str = "grid-";
    const MAX: usize = GRIDS;
    const NOUN: &'static str = "grid";
    const ONE: &'static str = "Live grid";
    const PLURAL: &'static str = "Live grids";

    fn id(&self) -> &str {
        &self.id
    }

    fn id_mut(&mut self) -> &mut String {
        &mut self.id
    }

    fn name_mut(&mut self) -> &mut String {
        &mut self.name
    }

    fn check(&mut self, name: &str) -> Result<(), String> {
        if !(1..=SIDE).contains(&self.columns) || !(1..=SIDE).contains(&self.rows) {
            return Err(format!(
                "`{name}` has 1 to {SIDE} columns and 1 to {SIDE} rows"
            ));
        }
        pads(self, name)?;
        self.pads.sort_by_key(|pad| pad.at);
        Ok(())
    }
}

fn pads(grid: &Grid, name: &str) -> Result<(), String> {
    let cells = u16::from(grid.columns) * u16::from(grid.rows);
    for (index, pad) in grid.pads.iter().enumerate() {
        let at = pad.at;
        if at >= cells {
            return Err(format!("`{name}` has a pad outside its {cells} cells"));
        }
        if grid.pads.iter().take(index).any(|kept| kept.at == at) {
            return Err(format!("`{name}` has two pads in the cell {at}"));
        }
        target(pad).map_err(|error| format!("`{name}`, cell {at}: {error}"))?;
    }
    Ok(())
}

fn target(pad: &Pad) -> Result<(), String> {
    let track_id = |track: &str| {
        if is_id(track) {
            Ok(())
        } else {
            Err(format!("`{track}` is not a track id"))
        }
    };
    if pad.kind != Kind::Action && pad.action.is_some() {
        return Err("only an action pad has an `action`".to_owned());
    }
    match (pad.kind, pad.scene.as_deref(), pad.track.as_deref()) {
        (Kind::Action, None, None) if pad.action.is_some() => Ok(()),
        (Kind::Basic, Some(scene), None) => {
            if scene.is_empty() || scene.len() > SCENE_MAX || scene.chars().any(char::is_control) {
                Err(format!("`{scene}` is not a basic scene id"))
            } else {
                Ok(())
            }
        }
        (Kind::Stage, Some(scene), track) => {
            if !is_id(scene) {
                return Err(format!("`{scene}` is not a Stage scene id"));
            }
            track.map_or(Ok(()), track_id)
        }
        (Kind::Track, None, Some(track)) => track_id(track),
        (Kind::Basic, ..) => Err("a basic pad has a `scene` and no `track`".to_owned()),
        (Kind::Stage, ..) => Err("a Stage pad has a `scene`".to_owned()),
        (Kind::Track, ..) => Err("a track pad has a `track` and no `scene`".to_owned()),
        (Kind::Action, ..) => {
            Err("an action pad has an `action` and no `scene` or `track`".to_owned())
        }
    }
}

pub(crate) type Store = JsonStore<Live>;

#[cfg(test)]
mod tests;
