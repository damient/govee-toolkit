//! `/api/pads`. The server keeps the grids, so that every client sees them.

use std::{fs, io};

use axum::Json;
use axum::response::{IntoResponse, Response};
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::storage::Storage;
use crate::store::{Checked, Entry, JsonStore, Listed, read_list, version};
use crate::work::is_id;

pub(crate) const VERSION: &str = "0.1.0";
const GRIDS: usize = 64;
const SIDE: u8 = 8;
const SCENE_MAX: usize = 128;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Pads {
    version: String,
    grids: Vec<Grid>,
}

impl Default for Pads {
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
    /// The room that the grid belongs to. `None`: every room.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    room: Option<String>,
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
    Track,
    Action,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Action {
    On,
    Off,
    Pause,
    Stop,
}

/// A pad does not check its item: Studio shows a gone item as missing.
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

impl Checked for Pads {
    fn checked(self) -> Result<Self, String> {
        version(&self.version, VERSION, "pad grids")?;
        Ok(Self {
            grids: read_list(self.grids)?,
            ..Self::default()
        })
    }
}

impl Listed for Pads {
    type Entry = Grid;
    const AREA: &'static str = "pads";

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
    const ONE: &'static str = "Pad grid";
    const PLURAL: &'static str = "Pad grids";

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
        if let Some(room) = &self.room
            && !is_id(room)
        {
            return Err(format!("`{room}` is not a room id"));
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

pub(crate) type Store = JsonStore<Pads>;

#[derive(Debug, Default)]
pub(crate) struct Gone {
    pub(crate) stage: Vec<(Option<String>, String)>,
    pub(crate) basic: Vec<String>,
}

impl Gone {
    fn names(&self, pad: &Pad) -> bool {
        let Some(scene) = &pad.scene else {
            return false;
        };
        match pad.kind {
            Kind::Stage => self
                .stage
                .iter()
                .any(|(track, id)| id == scene && *track == pad.track),
            Kind::Basic => self.basic.contains(scene),
            Kind::Track | Kind::Action => false,
        }
    }
}

impl Pads {
    pub(crate) fn linked(&self, gone: &Gone) -> usize {
        let pads = self.grids.iter().flat_map(|grid| &grid.pads);
        pads.filter(|pad| gone.names(pad)).count()
    }
}

/// `room` is the room that goes: a grid of that room keeps its pads and belongs
/// to every room.
pub(crate) fn unlink(grids: &mut [Grid], gone: &Gone, room: &str) {
    for grid in grids {
        grid.pads.retain(|pad| !gone.names(pad));
        if grid.room.as_deref() == Some(room) {
            grid.room = None;
        }
    }
}

/// Moves the `live.json` of an older server when no `pads.json` exists.
pub(crate) fn open(storage: Option<&Storage>) -> io::Result<Store> {
    if let Some(storage) = storage {
        let old = storage.old_pads();
        let new = storage.pads();
        if old.is_file() && !new.exists() {
            fs::rename(&old, &new)?;
        }
    }
    Store::open(storage.map(Storage::pads))
}

#[cfg(test)]
mod tests;
