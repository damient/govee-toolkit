//! `live.json` and `/api/live`. A grid of Live holds pads, and each pad
//! names a basic scene, a Stage scene, a track or an action. Studio plays a
//! pad: the server keeps the grids, so every client shows the same ones.

use std::sync::Arc;

use axum::Json;
use axum::extract::{Path as AxumPath, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::store::{Checked, JsonStore, NAME_MAX, last_id};
use crate::work::is_id;
use crate::{events, refuse, storage};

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
        if self.version != VERSION {
            return Err(format!(
                "the Live grids have the version {}, which this server does not read: update govee-server",
                self.version
            ));
        }
        if self.grids.iter().any(|grid| grid.id.is_empty()) {
            return Err("the Live grids are not valid: a grid has no id".to_owned());
        }
        Ok(Self {
            grids: valid(self.grids)?,
            ..Self::default()
        })
    }
}

fn valid(grids: Vec<Grid>) -> Result<Vec<Grid>, String> {
    if grids.len() > GRIDS {
        return Err(format!("there are more than {GRIDS} Live grids"));
    }
    let mut next = last_id(grids.iter().map(|grid| grid.id.as_str()), "grid-");
    let mut out: Vec<Grid> = Vec::with_capacity(grids.len());
    for mut grid in grids {
        let name = grid.name.trim().to_owned();
        if name.is_empty() || name.chars().count() > NAME_MAX || name.chars().any(char::is_control)
        {
            return Err(format!("a grid name has 1 to {NAME_MAX} characters"));
        }
        if !(1..=SIDE).contains(&grid.columns) || !(1..=SIDE).contains(&grid.rows) {
            return Err(format!(
                "`{name}` has 1 to {SIDE} columns and 1 to {SIDE} rows"
            ));
        }
        pads(&grid, &name)?;
        grid.pads.sort_by_key(|pad| pad.at);
        let mut id = grid.id.trim().to_owned();
        if id.is_empty() {
            next += 1;
            id = format!("grid-{next}");
        }
        if out.iter().any(|kept| kept.id == id) {
            return Err(format!("two Live grids have the id `{id}`"));
        }
        grid.id = id;
        grid.name = name;
        out.push(grid);
    }
    Ok(out)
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

#[derive(Debug)]
struct Refusal(StatusCode, String);

impl From<std::io::Error> for Refusal {
    fn from(error: std::io::Error) -> Self {
        Self(StatusCode::INTERNAL_SERVER_ERROR, error.to_string())
    }
}

fn slot<'a>(list: &'a mut [Grid], id: &str) -> Result<&'a mut Grid, Refusal> {
    list.iter_mut().find(|grid| grid.id == id).ok_or_else(|| {
        Refusal(
            StatusCode::NOT_FOUND,
            format!("there is no Live grid `{id}`"),
        )
    })
}

impl Store {
    fn edit(
        &self,
        edit: impl FnOnce(&mut Vec<Grid>) -> Result<(), Refusal>,
    ) -> Result<Option<Arc<Live>>, Refusal> {
        self.try_update(|live| {
            edit(&mut live.grids)?;
            let list = std::mem::take(&mut live.grids);
            live.grids = valid(list).map_err(|e| Refusal(StatusCode::BAD_REQUEST, e))?;
            Ok(())
        })
    }
}

fn answer(live: &Live) -> Response {
    Json(json!({ "grids": live.grids })).into_response()
}

pub(crate) async fn get(State(store): State<Arc<Store>>) -> Response {
    answer(&store.get())
}

async fn change(
    store: Arc<Store>,
    edit: impl FnOnce(&mut Vec<Grid>) -> Result<(), Refusal> + Send + 'static,
) -> Response {
    let shared = Arc::clone(&store);
    let edited = storage::blocking(move || Ok(shared.edit(edit))).await;
    match edited {
        Ok(Ok(Some(live))) => events::changed(answer(&live), vec!["live"]),
        Ok(Ok(None)) => answer(&store.get()),
        Ok(Err(Refusal(status, error))) => refuse(status, &error),
        Err(e) => refuse(StatusCode::INTERNAL_SERVER_ERROR, &e.to_string()),
    }
}

pub(crate) async fn add(State(store): State<Arc<Store>>, Json(mut grid): Json<Grid>) -> Response {
    grid.id = String::new();
    change(store, move |list| {
        list.push(grid);
        Ok(())
    })
    .await
}

pub(crate) async fn replace(
    State(store): State<Arc<Store>>,
    AxumPath(id): AxumPath<String>,
    Json(mut grid): Json<Grid>,
) -> Response {
    change(store, move |list| {
        let kept = slot(list, &id)?;
        grid.id = id;
        *kept = grid;
        Ok(())
    })
    .await
}

pub(crate) async fn remove(
    State(store): State<Arc<Store>>,
    AxumPath(id): AxumPath<String>,
) -> Response {
    change(store, move |list| {
        slot(list, &id)?;
        list.retain(|grid| grid.id != id);
        Ok(())
    })
    .await
}

#[cfg(test)]
mod tests;
