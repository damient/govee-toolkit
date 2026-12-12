//! The preview of the state of a light: `docs/stage.md`, "Cue".

use govee_toolkit::codec::white;

use super::LightState;
use crate::change::Zones;

/// No cue set the look yet, or a scene of the device with no palette.
const GREY: [u8; 3] = [96, 96, 96];

fn zone(p: usize, pixels: usize, zones: usize) -> usize {
    p * zones / pixels.max(1)
}

/// `segments` is the zone count of the `segment` entry of the light. Without
/// it, each pixel is one zone. `palette` is the colors of the scene of the
/// look: the firmware animates the scene, so the preview shows them still.
#[must_use]
pub(crate) fn paint(
    state: &LightState,
    pixels: usize,
    segments: Option<usize>,
    palette: Option<&[[u8; 3]]>,
) -> Vec<[u8; 3]> {
    if state.power == Some(false) {
        return vec![[0; 3]; pixels];
    }
    let mut rgb = vec![GREY; pixels];
    if let Some(look) = &state.look {
        if let Some(color) = &look.color {
            rgb.fill(color.rgb());
        } else if let Some(kelvin) = look.color_temp {
            rgb.fill(white::rgb(kelvin));
        } else if let Some(draw) = &look.draw {
            for (p, px) in rgb.iter_mut().enumerate() {
                if let Some(color) = draw.get(zone(p, pixels, draw.len())) {
                    *px = color.rgb();
                }
            }
        } else if let (Some(_), Some(palette)) = (&look.scene, palette) {
            for (p, px) in rgb.iter_mut().enumerate() {
                if let Some(color) = palette.get(zone(p, pixels, palette.len())) {
                    *px = *color;
                }
            }
        } else if let Some(segment) = &look.segment {
            match segment {
                Zones::Every(every) => {
                    for (p, px) in rgb.iter_mut().enumerate() {
                        if let Some(color) = every.colors.get(zone(p, pixels, every.colors.len())) {
                            *px = color.rgb();
                        }
                    }
                }
                Zones::Listed(listed) => {
                    let zones = segments.unwrap_or(pixels);
                    for (p, px) in rgb.iter_mut().enumerate() {
                        let z = u16::try_from(zone(p, pixels, zones)).unwrap_or(u16::MAX);
                        if listed.zones.contains(&z) {
                            *px = listed.color.rgb();
                        }
                    }
                }
            }
        }
    }
    if let Some(brightness) = state.brightness {
        let k = brightness.clamp(0, 100);
        for px in &mut rgb {
            *px = px.map(|c| u8::try_from(i64::from(c) * k / 100).unwrap_or(u8::MAX));
        }
    }
    rgb
}
