//! `dreamview.json`: `docs/dreamview.md`, "Settings". A value out of range is
//! an error, never a clamp.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::store::{Checked, JsonStore, version};

pub(crate) const VERSION: &str = "0.1.0";

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Mode {
    #[default]
    Screen,
    Music,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Settings {
    pub(crate) version: String,
    pub(crate) mode: Mode,
    /// Empty: every light with a `lan` segment channel.
    pub(crate) lights: Vec<String>,
    /// Percent.
    pub(crate) brightness: u8,
    /// Percent, by device id. A light with no entry takes 100.
    pub(crate) light_brightness: BTreeMap<String, u8>,
    pub(crate) screen: Screen,
    pub(crate) music: Music,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Mapping {
    #[default]
    Grid,
    Room,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Screen {
    /// `None` is the main display.
    pub(crate) display: Option<String>,
    pub(crate) mapping: Mapping,
    pub(crate) grid: Grid,
    /// Can be `None` while `mapping` is `grid`.
    pub(crate) room: Option<RoomMap>,
    pub(crate) fps: u32,
    /// 1.0 keeps the colors.
    pub(crate) saturation: f64,
    /// The share of the previous color that a zone keeps at each tick.
    pub(crate) smoothing: f64,
    pub(crate) black_borders: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Grid {
    pub(crate) cols: u32,
    pub(crate) rows: u32,
    pub(crate) cells: Vec<Cell>,
}

/// The zones `from` to `to` of `device`, inclusive and 0-based, take the
/// color of the cell.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Cell {
    pub(crate) col: u32,
    pub(crate) row: u32,
    pub(crate) device: String,
    pub(crate) from: u32,
    pub(crate) to: u32,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Wall {
    #[default]
    North,
    East,
    South,
    West,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RoomMap {
    pub(crate) room: String,
    pub(crate) wall: Wall,
    pub(crate) mirror: bool,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum SourceKind {
    #[default]
    Output,
    Input,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Source {
    pub(crate) kind: SourceKind,
    /// `None` is the default device.
    pub(crate) id: Option<String>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Effect {
    #[default]
    Spectrum,
    Pulse,
    Energy,
    Wave,
    Flash,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Music {
    pub(crate) source: Source,
    pub(crate) effect: Effect,
    /// 0 to 100. 50 keeps the input as it is.
    pub(crate) sensitivity: u8,
    /// `#rrggbb`, 1 to 8 colors.
    pub(crate) palette: Vec<String>,
    /// 0 to 100.
    pub(crate) speed: u8,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            version: VERSION.to_owned(),
            mode: Mode::Screen,
            lights: Vec::new(),
            brightness: 100,
            light_brightness: BTreeMap::new(),
            screen: Screen {
                display: None,
                mapping: Mapping::Grid,
                grid: Grid {
                    cols: 16,
                    rows: 9,
                    cells: Vec::new(),
                },
                room: None,
                fps: 30,
                saturation: 1.3,
                smoothing: 0.4,
                black_borders: true,
            },
            music: Music {
                source: Source::default(),
                effect: Effect::Spectrum,
                sensitivity: 50,
                palette: vec!["#ff0044".to_owned(), "#00ccff".to_owned()],
                speed: 50,
            },
        }
    }
}

/// `#rrggbb`, either case.
pub(crate) fn parse_color(text: &str) -> Option<[u8; 3]> {
    let hex = text.strip_prefix('#').filter(|hex| hex.len() == 6)?;
    let byte = |at: usize| u8::from_str_radix(hex.get(at..at + 2)?, 16).ok();
    Some([byte(0)?, byte(2)?, byte(4)?])
}

fn within<T: PartialOrd + std::fmt::Display + Copy>(
    value: T,
    low: T,
    high: T,
    field: &str,
) -> Result<(), String> {
    if value < low || value > high {
        return Err(format!("`{field}` is {value}: write {low} to {high}"));
    }
    Ok(())
}

fn check_grid(grid: &Grid) -> Result<(), String> {
    within(grid.cols, 1, 96, "screen.grid.cols")?;
    within(grid.rows, 1, 54, "screen.grid.rows")?;
    for (index, cell) in grid.cells.iter().enumerate() {
        let at = |field: &str| format!("screen.grid.cells[{index}].{field}");
        within(cell.col, 0, grid.cols - 1, &at("col"))?;
        within(cell.row, 0, grid.rows - 1, &at("row"))?;
        if cell.device.trim().is_empty() {
            return Err(format!("`{}` is empty", at("device")));
        }
        if cell.from > cell.to {
            return Err(format!("`{}` is above `to`", at("from")));
        }
    }
    Ok(())
}

impl Settings {
    /// The first value out of range, with its field.
    pub(crate) fn check(&self) -> Result<(), String> {
        version(&self.version, VERSION, "DreamView settings")?;
        within(self.brightness, 0, 100, "brightness")?;
        for (device, level) in &self.light_brightness {
            within(*level, 0, 100, &format!("light_brightness.{device}"))?;
        }
        let screen = &self.screen;
        check_grid(&screen.grid)?;
        if screen.mapping == Mapping::Room && screen.room.is_none() {
            return Err("`screen.room` is null: the room mapping needs a room".to_owned());
        }
        if screen
            .room
            .as_ref()
            .is_some_and(|room| room.room.is_empty())
        {
            return Err("`screen.room.room` is empty".to_owned());
        }
        within(screen.fps, 5, 60, "screen.fps")?;
        within(screen.saturation, 1.0, 2.0, "screen.saturation")?;
        within(screen.smoothing, 0.0, 0.95, "screen.smoothing")?;
        let music = &self.music;
        within(music.sensitivity, 0, 100, "music.sensitivity")?;
        within(music.speed, 0, 100, "music.speed")?;
        within(
            music.palette.len(),
            1,
            8,
            "the color count of music.palette",
        )?;
        for (index, color) in music.palette.iter().enumerate() {
            if parse_color(color).is_none() {
                return Err(format!(
                    "`music.palette[{index}]` is `{color}`: write `#rrggbb`"
                ));
            }
        }
        Ok(())
    }

    /// 0 to 1, global and per light.
    pub(crate) fn level(&self, device: &str) -> f32 {
        let light = self.light_brightness.get(device).copied().unwrap_or(100);
        f32::from(self.brightness) * f32::from(light) / 10_000.0
    }

    pub(crate) fn palette(&self) -> Vec<[u8; 3]> {
        self.music
            .palette
            .iter()
            .filter_map(|color| parse_color(color))
            .collect()
    }
}

impl Checked for Settings {
    fn checked(self) -> Result<Self, String> {
        self.check()?;
        Ok(self)
    }
}

pub(crate) type Store = JsonStore<Settings>;
