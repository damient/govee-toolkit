use serde::Serialize;

use crate::codec::catalog::Device;
use crate::codec::{ArgBound, ArgRole, Mode, Role};
use crate::scenes::Scene;

/// What the role verbs of [`DeviceHandle`](crate::DeviceHandle) accept on one
/// mode. A verb at `false` or `None` fails with
/// [`Error::NoRoleCommand`](crate::Error::NoRoleCommand) or
/// [`Error::NoRoleArg`](crate::Error::NoRoleArg). The firmware can still
/// refuse a value.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[non_exhaustive]
// One field per role of the device file.
#[allow(clippy::struct_excessive_bools)]
pub struct Supported {
    /// `power` has an entry.
    pub power: bool,
    /// The bounds of `brightness`, or `None` without an entry or a range.
    pub brightness: Option<[i64; 2]>,
    /// `color` has an entry.
    pub color: bool,
    /// The bounds of `color_temp`, in kelvin, as for `brightness`.
    pub color_temp: Option<[i64; 2]>,
    /// `None` without an entry that paints zones by mask.
    pub segments: Option<Segments>,
    /// `gradient` has an entry.
    pub gradient: bool,
    /// The `count:` on the cells of `draw`, where it has an entry.
    pub draw: Option<usize>,
    /// `[columns, rows]` from `measurements.segment_grid`, where it holds
    /// [`Supported::draw`] cells. `None` for a strip.
    pub grid: Option<[usize; 2]>,
    /// The ranges of the scene type, one per entry of `scene`. Empty without
    /// an entry.
    pub scene: Vec<[i64; 2]>,
    /// `scene_builtin` has an entry.
    pub scene_builtin: bool,
    /// `None` without a `music` entry.
    pub music: Option<MusicSupport>,
    /// `None` without a `music_transfer` entry.
    pub music_transfer: Option<MusicTransferSupport>,
}

/// The arguments of the `music` entry of [`Supported::music`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[non_exhaustive]
pub struct MusicSupport {
    /// The bounds of the effect identifier. `None` where the mode refuses an
    /// identifier it does not know.
    pub effect: Option<[i64; 2]>,
    /// The bounds of the sensitivity. `None` without the argument.
    pub sensitivity: Option<[i64; 2]>,
    /// The entry takes a color to impose.
    pub color: bool,
    /// The entry takes the choice between on the beat and in fades.
    pub soft: bool,
}

/// The arguments of the `music_transfer` entry of
/// [`Supported::music_transfer`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[non_exhaustive]
pub struct MusicTransferSupport {
    /// The bounds of the effect identifier, as for [`MusicSupport::effect`].
    pub effect: Option<[i64; 2]>,
    /// The bounds of the sensitivity. `None` without the argument.
    pub sensitivity: Option<[i64; 2]>,
    /// The LED count that the formulas of `devices/music/` read:
    /// [`Supported::draw`]. `None` without a `draw` entry.
    pub leds: Option<usize>,
}

/// The zones of [`Supported::segments`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[non_exhaustive]
pub struct Segments {
    /// The zone count of the entry.
    pub zones: usize,
    /// Always `false`.
    #[deprecated(since = "1.19.0", note = "`segment()` arms no channel on any mode")]
    pub armed: bool,
}

impl Supported {
    /// Read the entries of `device` on `mode`.
    #[must_use]
    pub fn of(device: &Device, mode: Mode) -> Self {
        let has = |role| device.entry_for(mode, role).is_some();
        let draw = draw_cells(device, mode);
        Self {
            power: has(Role::Power),
            brightness: range(device, mode, Role::Brightness, ArgRole::Brightness),
            color: has(Role::Color),
            color_temp: range(device, mode, Role::ColorTemp, ArgRole::ColorTemp),
            segments: match bound(device, mode, Role::SegmentColorMasked, ArgRole::Zones) {
                #[allow(deprecated)]
                Some(ArgBound::Zones(zones)) => Some(Segments {
                    zones,
                    armed: false,
                }),
                _ => None,
            },
            gradient: has(Role::SegmentGradient),
            draw,
            grid: draw.and_then(|cells| grid(device, cells)),
            scene: device
                .entries_for(mode, Role::Scene)
                .filter_map(|(_, command)| command.range_of(ArgRole::SceneType))
                .collect(),
            scene_builtin: has(Role::SceneBuiltin),
            music: device
                .entry_for(mode, Role::Music)
                .map(|(_, command)| MusicSupport {
                    effect: range(device, mode, Role::Music, ArgRole::Effect),
                    sensitivity: range(device, mode, Role::Music, ArgRole::Sensitivity),
                    color: command.arg_for(ArgRole::ColorMode).is_some(),
                    soft: command.arg_for(ArgRole::Soft).is_some(),
                }),
            music_transfer: has(Role::MusicTransfer).then(|| MusicTransferSupport {
                effect: range(device, mode, Role::MusicTransfer, ArgRole::Effect),
                sensitivity: range(device, mode, Role::MusicTransfer, ArgRole::Sensitivity),
                leds: draw,
            }),
        }
    }

    /// [`DeviceHandle::scene`](crate::DeviceHandle::scene) accepts `scene`:
    /// a stored scene needs `scene_builtin`, another one a `scene` entry whose
    /// range of the scene type holds its type.
    #[must_use]
    pub fn plays(&self, scene: &Scene) -> bool {
        if scene.param.is_empty() {
            return self.scene_builtin;
        }
        self.scene
            .iter()
            .any(|&[low, high]| (low..=high).contains(&scene.scene_type))
    }
}

fn grid(device: &Device, cells: usize) -> Option<[usize; 2]> {
    let grid = device.measurements.extra.get("segment_grid")?;
    let [columns, rows] = serde_json::from_value::<[usize; 2]>(grid.clone()).ok()?;
    (columns.checked_mul(rows)? == cells).then_some([columns, rows])
}

fn bound(device: &Device, mode: Mode, role: Role, arg: ArgRole) -> Option<ArgBound> {
    let (_, command) = device.entry_for(mode, role)?;
    Some(command.args.get(command.arg_for(arg)?)?.bound())
}

/// The cell count of the `draw` entry: [`Supported::draw`].
pub(crate) fn draw_cells(device: &Device, mode: Mode) -> Option<usize> {
    match bound(device, mode, Role::Draw, ArgRole::Zones)? {
        ArgBound::Zones(cells) => Some(cells),
        _ => None,
    }
}

fn range(device: &Device, mode: Mode, role: Role, arg: ArgRole) -> Option<[i64; 2]> {
    device.entry_for(mode, role)?.1.range_of(arg)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::codec::Catalog;

    #[test]
    fn every_file_reads_and_a_light_with_power_has_a_brightness_range() {
        let catalog = Catalog::embedded().unwrap();
        let mut lights = 0;
        for device in catalog.devices() {
            let supported = Supported::of(device, Mode::Lan);
            if supported.power && supported.color {
                lights += 1;
                assert!(supported.brightness.is_some(), "{}", device.sku);
            }
            assert!(
                supported.segments.is_none_or(|segments| segments.zones > 0),
                "{}",
                device.sku
            );
        }
        assert!(lights > 0);
    }

    #[test]
    fn plays_a_stored_scene_and_the_types_of_the_range() {
        let catalog = Catalog::embedded().unwrap();
        let device = catalog.devices().find(|d| d.sku == "H6022").unwrap();
        let supported = Supported::of(device, Mode::Lan);
        let scene = |scene_type, param: &[u8]| Scene {
            name: "Test".to_owned(),
            category: "Test".to_owned(),
            code: 1,
            scene_type,
            param: param.to_vec(),
        };
        assert!(supported.plays(&scene(0, &[])));
        assert!(supported.plays(&scene(2, &[1])));
        assert!(supported.plays(&scene(5, &[1])));
        assert!(!supported.plays(&scene(3, &[1])));
    }
}
