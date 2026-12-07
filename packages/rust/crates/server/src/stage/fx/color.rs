//! Colors in linear RGB, 0 to 1 per channel.
//!
//! A gradient mixes its stops in `OKLab`, so that a blend of two hues keeps its
//! lightness and does not go grey.

// The formulas keep the one-letter names of their published form.
#![allow(clippy::many_single_char_names)]

/// A linear RGB color, 0 to 1 per channel.
pub type Rgb = [f32; 3];

/// White, `[1, 1, 1]`.
pub const WHITE: Rgb = [1.0, 1.0, 1.0];

/// Black, `[0, 0, 0]`.
pub const BLACK: Rgb = [0.0, 0.0, 0.0];

/// The entries of the table of a [`Gradient`].
const LUT: usize = 256;

/// One sRGB channel, 0 to 1, to linear.
#[must_use]
pub fn to_linear(c: f32) -> f32 {
    if c <= 0.040_45 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

/// `#rrggbb` (the `#` is optional) to linear RGB. `None` for any other text.
#[must_use]
pub fn hex(s: &str) -> Option<Rgb> {
    let s = s.strip_prefix('#').unwrap_or(s);
    if s.len() != 6 || !s.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let [_, r, g, b] = u32::from_str_radix(s, 16).ok()?.to_be_bytes();
    Some([r, g, b].map(|c| to_linear(f32::from(c) / 255.0)))
}

/// `#rrggbb` to linear RGB, with the `#`: the form that a scene and a
/// parameter take. `None` for any other text.
#[must_use]
pub(crate) fn color(s: &str) -> Option<Rgb> {
    if s.starts_with('#') { hex(s) } else { None }
}

/// A hue, saturation and value, each 0 to 1, to linear RGB. The hue wraps.
#[must_use]
pub fn hsv(h: f32, s: f32, v: f32) -> Rgb {
    let h = h.rem_euclid(1.0) * 6.0;
    let sector = h.floor();
    let f = h - sector;
    let p = v * (1.0 - s);
    let q = v * (1.0 - f * s);
    let t = v * (1.0 - (1.0 - f) * s);
    let c = match floor_index(sector) {
        0 => [v, t, p],
        1 => [q, v, p],
        2 => [p, v, t],
        3 => [p, q, v],
        4 => [t, p, v],
        _ => [v, p, q],
    };
    c.map(to_linear)
}

/// `a` to `b` by `k`, per channel. `k` is not clamped.
#[must_use]
pub fn mix(a: Rgb, b: Rgb, k: f32) -> Rgb {
    [
        a[0] + (b[0] - a[0]) * k,
        a[1] + (b[1] - a[1]) * k,
        a[2] + (b[2] - a[2]) * k,
    ]
}

/// Each channel of `c` times `k`.
#[must_use]
pub fn scale(c: Rgb, k: f32) -> Rgb {
    c.map(|x| x * k)
}

/// The hue of a pitch class (0 is C), on the circle of fifths: two notes a
/// fifth apart are 30 degrees apart.
#[must_use]
pub fn pitch_hue(pitch_class: u32) -> f32 {
    f32::from(u8::try_from((pitch_class * 7) % 12).unwrap_or(0)) / 12.0
}

fn oklab([r, g, b]: Rgb) -> Rgb {
    let l = (0.412_221_46 * r + 0.536_332_55 * g + 0.051_445_995 * b).cbrt();
    let m = (0.211_903_5 * r + 0.680_699_5 * g + 0.107_396_96 * b).cbrt();
    let s = (0.088_302_46 * r + 0.281_718_85 * g + 0.629_978_7 * b).cbrt();
    [
        0.210_454_26 * l + 0.793_617_8 * m - 0.004_072_047 * s,
        1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s,
        0.025_904_037 * l + 0.782_771_77 * m - 0.808_675_77 * s,
    ]
}

fn linear([l, a, b]: Rgb) -> Rgb {
    let l2 = (l + 0.396_337_78 * a + 0.215_803_76 * b).powi(3);
    let m2 = (l - 0.105_561_346 * a - 0.063_854_17 * b).powi(3);
    let s2 = (l - 0.089_484_18 * a - 1.291_485_5 * b).powi(3);
    [
        (4.076_741_7 * l2 - 3.307_711_6 * m2 + 0.230_969_94 * s2).max(0.0),
        (-1.268_438 * l2 + 2.609_757_4 * m2 - 0.341_319_38 * s2).max(0.0),
        (-0.004_196_086_3 * l2 - 0.703_418_6 * m2 + 1.707_614_7 * s2).max(0.0),
    ]
}

/// A cyclic gradient over a list of stops: `x` and `x + 1` give the same
/// color. The stops mix in `OKLab` with a smoothstep, into a table of 256
/// entries.
#[derive(Debug, Clone, PartialEq)]
pub struct Gradient {
    stops: Vec<Rgb>,
    lut: Vec<Rgb>,
}

impl Gradient {
    /// The gradient over `stops`. No stop gives black.
    #[must_use]
    pub fn new(stops: &[Rgb]) -> Self {
        let labs: Vec<Rgb> = stops.iter().copied().map(oklab).collect();
        let n = labs.len();
        let mut lut = Vec::with_capacity(LUT);
        for i in 0..LUT {
            if n == 0 {
                lut.push(BLACK);
                continue;
            }
            let x = index_f32(i) / index_f32(LUT) * index_f32(n);
            let a = floor_index(x) % n;
            let b = (a + 1) % n;
            let k = x - x.floor();
            let e = k * k * (3.0 - 2.0 * k);
            let pick = |j: usize| labs.get(j).copied().unwrap_or(BLACK);
            lut.push(linear(mix(pick(a), pick(b), e)));
        }
        Self {
            stops: stops.to_vec(),
            lut,
        }
    }

    /// The stops this gradient was built from.
    #[must_use]
    pub fn stops(&self) -> &[Rgb] {
        &self.stops
    }

    /// The color at `x`. The gradient repeats each unit.
    #[must_use]
    pub fn sample(&self, x: f32) -> Rgb {
        let i = floor_index(x.rem_euclid(1.0) * index_f32(LUT)) & (LUT - 1);
        self.lut.get(i).copied().unwrap_or(BLACK)
    }
}

/// The floor of `x` as an index. A value below 0, or `NaN`, gives 0.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
pub(crate) fn floor_index(x: f32) -> usize {
    x.max(0.0) as usize
}

/// An index to `f32`. Exact below 2^24, which every table here stays under.
#[allow(clippy::cast_precision_loss)]
pub(crate) fn index_f32(i: usize) -> f32 {
    i as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: Rgb, b: Rgb) -> bool {
        a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-4)
    }

    #[test]
    fn hex_is_linear() {
        assert_eq!(hex("#ffffff"), Some(WHITE));
        assert_eq!(hex("000000"), Some(BLACK));
        // 0x80 = 128: ((128/255 + 0.055) / 1.055)^2.4, as color.mjs.
        let c = hex("#800000").unwrap_or_default();
        assert!((c[0] - 0.215_860_5).abs() < 1e-6);
        assert_eq!(hex("#12345"), None);
        assert_eq!(hex("#gggggg"), None);
        assert_eq!(color("#ffffff"), Some(WHITE));
        assert_eq!(color("ffffff"), None);
        assert_eq!(color("##ffffff"), None);
    }

    #[test]
    fn gradient_wraps_and_hits_its_stops() {
        let red = [1.0, 0.0, 0.0];
        let blue = [0.0, 0.0, 1.0];
        let g = Gradient::new(&[red, blue]);
        assert!(close(g.sample(0.0), red));
        assert!(close(g.sample(0.5), blue));
        assert_eq!(g.sample(0.25), g.sample(1.25));
        assert_eq!(g.sample(-0.75), g.sample(0.25));
        assert_eq!(Gradient::new(&[]).sample(0.3), BLACK);
    }

    #[test]
    fn hsv_turns() {
        assert!(close(hsv(0.0, 1.0, 1.0), [1.0, 0.0, 0.0]));
        assert!(close(hsv(1.0 / 3.0, 1.0, 1.0), [0.0, 1.0, 0.0]));
        assert!(close(hsv(1.0, 0.0, 1.0), WHITE));
    }
}
