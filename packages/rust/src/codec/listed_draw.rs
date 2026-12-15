//! `devices/listed/draw.yaml`: the drawing that the phone controller offers a
//! listed model. A row adds a family with a `role: draw` entry to the shared
//! definition of the listing that holds the model, and bounds that entry for
//! the model.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use serde_norway::{Mapping, Value};

use super::catalog::{ArgRole, Device, Mode, Role};
use super::error::{Error, Result};
use super::load::{check_version, device_file};
use super::{Inner, Requires};

#[derive(Deserialize)]
struct Peek {
    #[serde(default)]
    adds: Option<Value>,
}

/// Whether the file of `devices/listed/` adds to listed models instead of
/// listing them.
pub(super) fn is_draw(yaml: &str) -> bool {
    serde_norway::from_str::<Peek>(yaml).is_ok_and(|peek| peek.adds.is_some())
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum Adds {
    Draw,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DrawFile {
    schema_version: u32,
    #[serde(default, rename = "requires")]
    _requires: Option<Requires>,
    #[serde(rename = "adds")]
    _adds: Adds,
    #[serde(rename = "source")]
    _source: String,
    models: Vec<DrawModel>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DrawModel {
    sku: String,
    draw: DrawRow,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct DrawRow {
    include: String,
    /// The bound of the `zones` and `colors` arguments.
    cells: u64,
    /// `measurements.segment_grid`.
    #[serde(default)]
    grid: Option<[u64; 2]>,
    #[serde(default)]
    defaults: BTreeMap<String, Value>,
}

impl Inner {
    /// Call after every listing, with the body of the shared definition of
    /// each listing. A model that a device file claims keeps the device file.
    pub(super) fn apply_draws(
        &mut self,
        file: &str,
        yaml: &str,
        bodies: &BTreeMap<String, Mapping>,
    ) -> Result<()> {
        let parsed: DrawFile = serde_norway::from_str(yaml).map_err(|e| device_file(file, e))?;
        check_version(file, parsed.schema_version)?;
        let mut seen = BTreeSet::new();
        // Many rows are identical, and the parse of a device is most of the
        // load.
        let mut built: BTreeMap<(String, String), Device> = BTreeMap::new();
        for row in parsed.models {
            let problem = |problem: &str| Error::ListedDraw {
                file: file.to_owned(),
                sku: row.sku.clone(),
                problem: problem.to_owned(),
            };
            if !seen.insert(row.sku.to_uppercase()) {
                return Err(problem("the file names the model twice"));
            }
            let Some(at) = self.index.get(&row.sku.to_uppercase()).copied() else {
                return Err(problem("no listing names the model"));
            };
            let Some(listed) = self.devices.get(at) else {
                return Err(problem("no listing names the model"));
            };
            let Some(listing) = listed.listing.clone() else {
                continue;
            };
            let key = (
                listing.clone(),
                serde_norway::to_string(&row.draw).map_err(|e| device_file(file, e))?,
            );
            let mut device = if let Some(device) = built.get(&key) {
                device.clone()
            } else {
                let body = bodies
                    .get(&listing)
                    .ok_or_else(|| problem("its listing has no body"))?;
                let device = self.drawn(file, &row.sku, body, &row.draw)?;
                built.insert(key, device.clone());
                device
            };
            device.sku.clone_from(&listed.sku);
            device.name.clone_from(&listed.name);
            device.category.clone_from(&listed.category);
            device.listing = Some(listing);
            if let Some(slot) = self.devices.get_mut(at) {
                *slot = device;
            }
        }
        Ok(())
    }

    fn drawn(&self, file: &str, sku: &str, body: &Mapping, draw: &DrawRow) -> Result<Device> {
        let problem = |problem: String| Error::ListedDraw {
            file: file.to_owned(),
            sku: sku.to_owned(),
            problem,
        };
        let family = self
            .families
            .get(&draw.include)
            .ok_or_else(|| Error::UnknownFamily {
                file: file.to_owned(),
                family: draw.include.clone(),
            })?;
        let mut body = body.clone();
        entry(&mut body, "include", Value::Sequence(Vec::new()))
            .as_sequence_mut()
            .ok_or_else(|| problem("`include:` is not a list".into()))?
            .push(draw.include.as_str().into());

        let mut found = false;
        for mode in Mode::ALL {
            for (name, command) in family.commands.get(mode) {
                if command.role != Some(Role::Draw) {
                    continue;
                }
                found = true;
                let mut args = Mapping::new();
                let mut bound = |arg: Option<&str>, key: &str, value: Value| {
                    let at = arg.map(|arg| entry(&mut args, arg, Value::Mapping(Mapping::new())));
                    if let Some(at) = at.and_then(Value::as_mapping_mut) {
                        at.insert(key.into(), value);
                    }
                };
                bound(command.arg_for(ArgRole::Zones), "count", draw.cells.into());
                bound(
                    command.arg_for(ArgRole::Colors),
                    "max_len",
                    draw.cells.into(),
                );
                for (arg, value) in &draw.defaults {
                    if !command.args.contains_key(arg) {
                        return Err(problem(format!("`{mode}.{name}` has no argument `{arg}`")));
                    }
                    bound(Some(arg), "default", value.clone());
                }
                let overrides = entry(&mut body, "overrides", Value::Mapping(Mapping::new()));
                let table = entry_of(overrides, mode.as_str())
                    .ok_or_else(|| problem("`overrides:` is not a map".into()))?;
                if table.contains_key(name.as_str()) {
                    return Err(problem(format!(
                        "the listing already overrides `{mode}.{name}`"
                    )));
                }
                let mut patch = Mapping::new();
                patch.insert("args".into(), Value::Mapping(args));
                table.insert(name.as_str().into(), Value::Mapping(patch));
            }
        }
        if !found {
            return Err(problem(format!(
                "`{}` declares no `role: draw` entry",
                draw.include
            )));
        }
        if let Some([columns, rows]) = draw.grid {
            if columns.checked_mul(rows) != Some(draw.cells) {
                return Err(problem(format!(
                    "a grid of {columns} by {rows} is not {} cells",
                    draw.cells
                )));
            }
            entry(&mut body, "measurements", Value::Mapping(Mapping::new()))
                .as_mapping_mut()
                .ok_or_else(|| problem("`measurements:` is not a map".into()))?
                .insert("segment_grid".into(), vec![columns, rows].into());
        }
        let text = serde_norway::to_string(&body).map_err(|e| device_file(file, e))?;
        self.parse_device(file, &text)
    }
}

fn entry<'a>(map: &'a mut Mapping, key: &str, empty: Value) -> &'a mut Value {
    map.entry(key.into()).or_insert(empty)
}

fn entry_of<'a>(value: &'a mut Value, key: &str) -> Option<&'a mut Mapping> {
    entry(value.as_mapping_mut()?, key, Value::Mapping(Mapping::new())).as_mapping_mut()
}
