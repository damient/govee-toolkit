//! The color choices of a scene, as the phone controller makes them: the
//! palette of its parameters, and the parameters with every color turned
//! around the hue circle. `docs/protocol/ble.md` 6.5 describes them.

mod spots;

use spots::Spot;

use crate::codec::frame::Token;
use crate::codec::{ArgRole, Command};

/// The hue turns, in degrees, that the phone controller offers for a scene.
/// The first one plays the scene as the library gives it.
pub const TONE_STEPS: [u16; 12] = [0, 30, 60, 90, 120, 150, 180, 210, 240, 270, 300, 330];

/// The most colors that a palette holds.
const PALETTE_LEN: usize = 5;

/// Where a layout of scene parameters keeps its colors.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Layout {
    /// A drawing of `docs/protocol/ble.md` 6.3, from the background on. Its
    /// palette starts with the background, then gives the color of the most
    /// cells first.
    Drawing,
    /// The parameters of library type 1.
    Rgb,
    /// The parameters of library type 2.
    Rgbic,
}

impl Layout {
    /// The bytes of the scene parameters `bytes` that hold the colors: a
    /// drawing after its marker byte. `None` for a drawing with no marker.
    pub(crate) fn colors(self, bytes: &[u8]) -> Option<&[u8]> {
        match self {
            Self::Drawing => bytes.get(1..),
            Self::Rgb | Self::Rgbic => Some(bytes),
        }
    }

    fn spots(self, bytes: &[u8]) -> Option<Vec<Spot>> {
        match self {
            Self::Drawing => spots::drawing(bytes),
            Self::Rgb => spots::rgb(bytes),
            Self::Rgbic => spots::rgbic(bytes),
        }
    }
}

impl Command {
    /// The palette of the scene parameters `param`, on a `scene` entry whose
    /// body turns the argument marked [`ArgRole::SceneParam`] by the argument
    /// marked [`ArgRole::SceneHue`]. See [`palette`].
    ///
    /// `None` for an entry that does not turn its scenes, and for parameters
    /// that break its layout.
    #[must_use]
    pub fn scene_palette(&self, param: &[u8]) -> Option<Vec<[u8; 3]>> {
        let wanted = (
            self.arg_for(ArgRole::SceneParam)?,
            self.arg_for(ArgRole::SceneHue)?,
        );
        let chunked = crate::codec::chunk::layout(
            "scene",
            self.body.as_deref()?,
            self.chunk.as_ref()?,
            &self.parsed_chunk,
        )
        .ok()?;
        let layout = chunked
            .body()
            .tokens()
            .iter()
            .find_map(|token| match token {
                Token::Turned { param, hue, layout }
                    if (param.as_str(), hue.as_str()) == wanted =>
                {
                    Some(*layout)
                }
                _ => None,
            })?;
        palette(layout, layout.colors(param)?)
    }
}

fn color(bytes: &[u8], at: usize) -> Option<[u8; 3]> {
    bytes.get(at..at + 3)?.try_into().ok()
}

/// The palette of `bytes` in `layout`, as the phone controller builds it:
/// the colors in the order of the layout. Black, grey, near white and dark
/// colors are left out, and so is a repeated color. At most five colors.
///
/// `None` for bytes that break the layout. An empty list for bytes with no
/// color to turn.
#[must_use]
pub fn palette(layout: Layout, bytes: &[u8]) -> Option<Vec<[u8; 3]>> {
    let spots = layout.spots(bytes)?;
    let mut counted: Vec<([u8; 3], usize)> = Vec::new();
    for spot in &spots {
        let rgb = color(bytes, spot.at)?;
        match counted.iter_mut().find(|(c, _)| *c == rgb) {
            Some((_, n)) => *n += spot.cells,
            None => counted.push((rgb, spot.cells)),
        }
    }
    if layout == Layout::Drawing {
        // The background keeps its place. A stable sort keeps the first
        // appearance first among equal counts.
        counted
            .get_mut(1..)?
            .sort_by_key(|(_, n)| std::cmp::Reverse(*n));
    }
    let mut out: Vec<[u8; 3]> = Vec::new();
    for (rgb, _) in counted {
        if vivid(rgb) && !out.contains(&rgb) {
            out.push(rgb);
        }
    }
    out.truncate(PALETTE_LEN);
    Some(out)
}

/// `bytes` with every color of `layout` turned by `degrees` around the hue
/// circle. A turn of 0 gives the bytes back as they are.
///
/// # Errors
///
/// A reason, for bytes that break the layout. A turn of 0 accepts any bytes.
pub fn turn(layout: Layout, bytes: &[u8], degrees: u16) -> Result<Vec<u8>, &'static str> {
    let mut out = bytes.to_vec();
    if degrees.is_multiple_of(360) {
        return Ok(out);
    }
    let broken = "parameters in the layout of their colors";
    for spot in layout.spots(bytes).ok_or(broken)? {
        let rgb = color(bytes, spot.at).ok_or(broken)?;
        if let Some(slot) = out.get_mut(spot.at..spot.at + 3) {
            slot.copy_from_slice(&turn_color(rgb, degrees));
        }
    }
    Ok(out)
}

/// `rgb` turned by `degrees` around the hue circle, with the saturation and
/// the value kept. The rounding is the one of the phone controller, so the
/// bytes match the bytes that it sends.
#[must_use]
pub fn turn_color(rgb: [u8; 3], degrees: u16) -> [u8; 3] {
    if degrees.is_multiple_of(360) {
        return rgb;
    }
    let [hue, saturation, value] = hsv(rgb);
    let turned = (hue + f32::from(degrees % 360)) % 360.0;
    from_hsv(turned, saturation, value)
}

/// The channels are compared as bytes, which gives the branches of the
/// phone controller without a comparison of two floats.
fn hsv(rgb: [u8; 3]) -> [f32; 3] {
    let [red, green, blue] = rgb;
    let top = red.max(green).max(blue);
    let bottom = red.min(green).min(blue);
    let unit = |c: u8| f32::from(c) / 255.0;
    let (value, delta) = (unit(top), unit(top) - unit(bottom));
    let sector = if top == bottom {
        0.0
    } else if top == red {
        ((unit(green) - unit(blue)) / delta) % 6.0
    } else if top == green {
        (unit(blue) - unit(red)) / delta + 2.0
    } else {
        (unit(red) - unit(green)) / delta + 4.0
    };
    let mut hue = sector * 60.0;
    if hue < 0.0 {
        hue += 360.0;
    }
    let saturation = if top == 0 { 0.0 } else { delta / value };
    [hue, saturation, value]
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn from_hsv(hue: f32, saturation: f32, value: f32) -> [u8; 3] {
    let chroma = saturation * value;
    let second = (1.0 - ((hue / 60.0) % 2.0 - 1.0).abs()) * chroma;
    let base = value - chroma;
    let (red, green, blue) = match hue {
        h if h < 60.0 => (chroma, second, 0.0),
        h if h < 120.0 => (second, chroma, 0.0),
        h if h < 180.0 => (0.0, chroma, second),
        h if h < 240.0 => (0.0, second, chroma),
        h if h < 300.0 => (second, 0.0, chroma),
        _ => (chroma, 0.0, second),
    };
    // The phone controller truncates, it does not round.
    let byte = |c: f32| ((c + base) * 255.0).clamp(0.0, 255.0) as u8;
    [byte(red), byte(green), byte(blue)]
}

/// The filter of the phone controller: a color that a turn changes in a way
/// that the eye sees.
fn vivid(rgb: [u8; 3]) -> bool {
    let [_, saturation, value] = hsv(rgb);
    let black = rgb.iter().all(|c| *c <= 1);
    let grey = rgb.iter().all(|c| *c == rgb[0]);
    !(black || grey || (saturation <= 0.05 && value >= 0.85) || value <= 0.2)
}

#[cfg(test)]
mod tests;
