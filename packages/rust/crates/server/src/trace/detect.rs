//! The lit LEDs of a photo. A blob of bright, saturated pixels holds one LED
//! or a run of LEDs that touch on the photo, so each blob splits by hue: each
//! part is one spot, and its hue gives its place along the light.

use serde::Deserialize;

use super::{LAST_HUE, Mark};

/// The tuning that Studio shows as sliders.
#[derive(Debug, Clone, Copy, Deserialize)]
pub(crate) struct Params {
    /// The lowest brightness of a lit pixel, 0 to 1.
    pub(crate) value_min: f64,
    /// The lowest saturation of a lit pixel, 0 to 1. A white core of an
    /// over-exposed LED falls below it, and its colored halo stays.
    pub(crate) saturation_min: f64,
    /// The count of hues that the light shows, 2 at least.
    pub(crate) zones: u32,
    /// How much brighter than its surroundings a lit pixel is, 0 to 1. A lit
    /// floor or the glow of a light on a sheet is about as bright as what
    /// surrounds it, and an LED is a bright point.
    #[serde(default = "contrast")]
    pub(crate) contrast_min: f64,
}

fn contrast() -> f64 {
    0.1
}

impl Params {
    pub(crate) fn check(&self) -> Result<(), &'static str> {
        let unit = |x: f64| (0.0..=1.0).contains(&x);
        if !unit(self.value_min) || !unit(self.saturation_min) || !unit(self.contrast_min) {
            return Err("`value_min`, `saturation_min` and `contrast_min` must be 0 to 1");
        }
        if self.zones < 2 {
            return Err("`zones` must be 2 or more");
        }
        Ok(())
    }
}

/// An RGB image, 3 bytes a pixel, row after row.
#[derive(Debug)]
pub(crate) struct Rgb {
    pub(crate) width: usize,
    pub(crate) height: usize,
    pub(crate) data: Vec<u8>,
}

/// Hue in degrees, saturation and value 0 to 1.
fn hsv([r, g, b]: [u8; 3]) -> (f64, f64, f64) {
    let [r, g, b] = [r, g, b].map(|c| f64::from(c) / 255.0);
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let d = max - min;
    let s = if max > 0.0 { d / max } else { 0.0 };
    let h = if d <= 0.0 {
        0.0
    } else if r >= g && r >= b {
        60.0 * ((g - b) / d).rem_euclid(6.0)
    } else if g >= b {
        60.0 * ((b - r) / d + 2.0)
    } else {
        60.0 * ((r - g) / d + 4.0)
    };
    (h, s, max)
}

/// A blob larger than one part in this of the photo is a lamp or a window, not
/// a light.
const MAX_SHARE: usize = 20;
/// The most parts of one blob: the hue resolution of a camera.
const MAX_PARTS: u32 = 256;
const MIN_PIXELS: usize = 3;
/// Above this count, a camera cannot tell two neighbour hues apart, and the
/// hue is a place on a continuous scale.
const SNAP_ZONES: u32 = 24;

#[derive(Default, Clone, Copy)]
struct Part {
    n: usize,
    x: f64,
    y: f64,
    /// The sum of the hue vectors, weighted by saturation and value.
    hx: f64,
    hy: f64,
}

/// The mean of `values` over the square of side `2 r + 1` about each pixel,
/// cut at the edges of the photo.
// Every index stays inside the summed table of `(w + 1) × (h + 1)`.
#[allow(clippy::indexing_slicing)]
fn local_means(values: &[f64], w: usize, h: usize, r: usize) -> Vec<f64> {
    let stride = w + 1;
    let mut sum = vec![0.0; stride * (h + 1)];
    for y in 0..h {
        let mut row = 0.0;
        for x in 0..w {
            row += values[y * w + x];
            sum[(y + 1) * stride + x + 1] = sum[y * stride + x + 1] + row;
        }
    }
    let mut means = Vec::with_capacity(w * h);
    for y in 0..h {
        let (y0, y1) = (y.saturating_sub(r), (y + r + 1).min(h));
        for x in 0..w {
            let (x0, x1) = (x.saturating_sub(r), (x + r + 1).min(w));
            let total = sum[y1 * stride + x1] - sum[y0 * stride + x1] - sum[y1 * stride + x0]
                + sum[y0 * stride + x0];
            means.push(total / ((y1 - y0) * (x1 - x0)) as f64);
        }
    }
    means
}

/// The spots of `image`, in no order.
pub(crate) fn detect(image: &Rgb, params: &Params) -> Vec<Mark> {
    let (w, h) = (image.width, image.height);
    let hsvs: Vec<(f64, f64, f64)> = image
        .data
        .as_chunks::<3>()
        .0
        .iter()
        .map(|p| hsv(*p))
        .collect();
    let values: Vec<f64> = hsvs.iter().map(|(_, _, v)| *v).collect();
    // About the size of an LED and its halo on a photo of 1600 pixels.
    let means = local_means(&values, w, h, (w.max(h) / 100).max(4));
    let lit: Vec<Option<(f64, f64)>> = hsvs
        .iter()
        .zip(&means)
        .map(|((hue, s, v), mean)| {
            let bright = *v >= params.value_min && v - mean >= params.contrast_min;
            (bright && *s >= params.saturation_min).then_some((*hue, s * v))
        })
        .collect();
    let mut seen = vec![false; lit.len()];
    let mut stack = Vec::new();
    let max = (w * h / MAX_SHARE).max(16);
    let mut marks = Vec::new();
    for start in 0..lit.len() {
        if seen.get(start).copied().unwrap_or(true) || lit.get(start).copied().flatten().is_none() {
            continue;
        }
        let mut parts: std::collections::BTreeMap<u32, Part> = std::collections::BTreeMap::new();
        let mut size = 0;
        stack.push(start);
        if let Some(s) = seen.get_mut(start) {
            *s = true;
        }
        while let Some(i) = stack.pop() {
            let Some((hue, weight)) = lit.get(i).copied().flatten() else {
                continue;
            };
            let (x, y) = (i % w, i / w);
            size += 1;
            if let Some(t) = place(hue, params.zones) {
                let part = parts.entry(bucket(t, params.zones)).or_default();
                part.n += 1;
                part.x += x as f64;
                part.y += y as f64;
                let (sin, cos) = hue.to_radians().sin_cos();
                part.hx += cos * weight;
                part.hy += sin * weight;
            }
            for (dx, dy) in [
                (-1, -1),
                (0, -1),
                (1, -1),
                (-1, 0),
                (1, 0),
                (-1, 1),
                (0, 1),
                (1, 1),
            ] {
                let (Some(nx), Some(ny)) = (x.checked_add_signed(dx), y.checked_add_signed(dy))
                else {
                    continue;
                };
                if nx >= w || ny >= h {
                    continue;
                }
                let j = ny * w + nx;
                if lit.get(j).copied().flatten().is_some() && seen.get(j) == Some(&false) {
                    if let Some(s) = seen.get_mut(j) {
                        *s = true;
                    }
                    stack.push(j);
                }
            }
        }
        if size > max {
            continue;
        }
        for part in parts.values().filter(|p| p.n >= MIN_PIXELS) {
            let mean = part.hy.atan2(part.hx).to_degrees().rem_euclid(360.0);
            if let Some(t) = place(mean, params.zones) {
                let n = part.n as f64;
                marks.push([part.x / n, part.y / n, t]);
            }
        }
    }
    marks
}

/// The part of a blob that holds the place `t`.
// `t` is 0 to 1, so the product fits.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn bucket(t: f64, zones: u32) -> u32 {
    let parts = zones.clamp(2, MAX_PARTS) - 1;
    (t * f64::from(parts)).round() as u32
}

/// The place along the light of a hue, or `None` for a hue outside the scale.
/// Few zones snap the hue to the nearest zone, as each zone shows one hue.
fn place(hue: f64, zones: u32) -> Option<f64> {
    let step = LAST_HUE / f64::from(zones.max(2) - 1);
    // Few zones: half a step, so that two zones do not overlap. Many zones: the
    // ends of the scale take what a camera shows of them, a red that drifts
    // toward magenta and a violet past 300°.
    let tolerance = if zones <= SNAP_ZONES {
        (step / 2.0).min(30.0)
    } else {
        30.0
    };
    let hue = if hue > LAST_HUE + tolerance {
        hue - 360.0
    } else {
        hue
    };
    if hue < -tolerance || hue > LAST_HUE + tolerance {
        return None;
    }
    let t = (hue / LAST_HUE).clamp(0.0, 1.0);
    if zones <= SNAP_ZONES {
        let k = (t * f64::from(zones - 1)).round();
        return Some(k / f64::from(zones - 1));
    }
    Some(t)
}
