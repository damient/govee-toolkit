//! The preview of the state of a light: `docs/stage.md`, "Cue".

use govee_toolkit::codec::white;

use super::LightState;
use crate::change::Zones;

/// A look that the preview cannot know: no cue set it yet, or a scene of
/// the device, which the firmware animates.
const GREY: [u8; 3] = [96, 96, 96];

/// The zone of pixel `p` among `pixels`, when the light has `zones` zones.
fn zone(p: usize, pixels: usize, zones: usize) -> usize {
    p * zones / pixels.max(1)
}

/// The colors of the `pixels` pixels of a light in `state`. `segments` is
/// the zone count of its `segment` entry, if known: without it, one zone
/// per pixel.
#[must_use]
pub(crate) fn paint(state: &LightState, pixels: usize, segments: Option<usize>) -> Vec<[u8; 3]> {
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
