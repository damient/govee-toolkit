//! The look of a light before a scene. Without a blackout, the scene comes in
//! from it over the transition of the server.

use govee_toolkit::DeviceStatus;
use govee_toolkit::codec::white;

use super::lights::resample;
use super::palettes::SceneLibrary;
use crate::fade::plan::channel;
use crate::shown::Look;
use crate::studio::Hex;

/// One color per zone, as the light showed it at its brightness before the
/// scene.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Before {
    colors: Vec<[u8; 3]>,
    /// The brightness before the scene over the brightness of the scene.
    ratio: f64,
    /// The brightness before the scene, `None` when the light gave none.
    brightness: Option<i64>,
}

impl Before {
    /// `None` when no color describes the look: a music effect, or a light
    /// that gives no color.
    pub(crate) fn of(
        status: &DeviceStatus,
        look: Option<&Look>,
        library: Option<&SceneLibrary>,
        zones: usize,
        brightness: u8,
    ) -> Option<Self> {
        let zones = zones.max(1);
        let ratio = status
            .brightness
            .and_then(|b| i32::try_from(b).ok())
            .map_or(1.0, |b| f64::from(b) / f64::from(brightness.max(1)));
        if status.on == Some(false) {
            return Some(Self {
                colors: vec![[0; 3]; zones],
                ratio,
                brightness: status.brightness,
            });
        }
        let base = if status.is_white() {
            status.color_temp_kelvin.map(white::rgb)
        } else {
            status.color
        };
        let colors = match look {
            Some(Look::Drawing(hexes)) => {
                let rgb: Vec<u8> = hexes.iter().flat_map(Hex::rgb).collect();
                resample(&rgb, zones)
            }
            Some(Look::Painted(painted, _)) => {
                let rgb: Vec<u8> = painted
                    .iter()
                    .flat_map(|zone| zone.as_ref().map(Hex::rgb).or(base).unwrap_or_default())
                    .collect();
                resample(&rgb, zones)
            }
            Some(Look::Scene(scene, hue)) => {
                match library.and_then(|library| library.palette(scene, *hue)) {
                    Some(palette) => spread(&palette, zones),
                    None => vec![base?; zones],
                }
            }
            Some(Look::Music(_)) | None => vec![base?; zones],
        };
        Some(Self {
            colors,
            ratio,
            brightness: status.brightness,
        })
    }

    pub(crate) fn brightness(&self) -> Option<i64> {
        self.brightness
    }

    /// `f` goes from 0, the look before, to 1, the scene. With `scaled`, the
    /// light runs at the brightness of the scene, so the look before is
    /// scaled by the ratio of the two brightness values to look the same.
    pub(crate) fn mix(&self, scene: &[[u8; 3]], f: f64, scaled: bool) -> Vec<[u8; 3]> {
        let ratio = if scaled { self.ratio } else { 1.0 };
        let f = f.clamp(0.0, 1.0);
        scene
            .iter()
            .enumerate()
            .map(|(zone, to)| {
                let from = self.colors.get(zone).copied().unwrap_or_default();
                let mut out = [0; 3];
                for ((out, from), to) in out.iter_mut().zip(from).zip(to) {
                    // A ratio above 1 saturates at 255.
                    *out = channel(channel(0, from, ratio), *to, f);
                }
                out
            })
            .collect()
    }
}

/// The palette in equal parts along the light.
fn spread(palette: &[[u8; 3]], zones: usize) -> Vec<[u8; 3]> {
    let n = palette.len();
    (0..zones)
        .map(|zone| palette.get(zone * n / zones).copied().unwrap_or_default())
        .collect()
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    fn status(on: bool, brightness: i64, color: [u8; 3]) -> DeviceStatus {
        DeviceStatus {
            id: govee_toolkit::DeviceId::new("AA"),
            on: Some(on),
            brightness: Some(brightness),
            color: Some(color),
            color_temp_kelvin: None,
            raw: serde_json::Value::Null,
        }
    }

    #[test]
    fn a_solid_color_fills_every_zone_and_mixes_into_the_scene() {
        let before = Before::of(&status(true, 50, [200, 0, 0]), None, None, 2, 100).unwrap();
        let scene = [[0, 0, 200], [0, 0, 200]];
        assert_eq!(before.mix(&scene, 0.0, false), [[200, 0, 0]; 2]);
        // At the brightness of the scene, half the brightness is half the
        // color.
        assert_eq!(before.mix(&scene, 0.0, true), [[100, 0, 0]; 2]);
        assert_eq!(before.mix(&scene, 0.5, true), [[50, 0, 100]; 2]);
        assert_eq!(before.mix(&scene, 1.0, true), scene);
    }

    #[test]
    fn a_light_that_is_off_starts_from_black() {
        let before = Before::of(&status(false, 80, [9, 9, 9]), None, None, 3, 100).unwrap();
        assert_eq!(before.mix(&[[90, 90, 90]], 0.0, true), [[0, 0, 0]]);
    }

    #[test]
    fn a_drawing_gives_its_colors_and_a_music_effect_gives_the_color_of_the_light() {
        let drawing = Look::Drawing(vec![[255, 0, 0].into(), [0, 255, 0].into()].into());
        let lit = status(true, 100, [1, 2, 3]);
        let before = Before::of(&lit, Some(&drawing), None, 2, 100).unwrap();
        assert_eq!(before.colors, [[255, 0, 0], [0, 255, 0]]);
        let dark = DeviceStatus { color: None, ..lit };
        assert_eq!(Before::of(&dark, None, None, 2, 100), None);
    }

    #[test]
    fn a_palette_goes_in_equal_parts_along_the_light() {
        assert_eq!(
            spread(&[[1, 0, 0], [2, 0, 0]], 4),
            [[1, 0, 0], [1, 0, 0], [2, 0, 0], [2, 0, 0]]
        );
    }
}
