//! The work on colors that every mapping shares. A color is `[f32; 3]` from 0
//! to 255 until the last step, so that the smoothing keeps its fractions.

use super::source::Image;

pub(crate) type Rgb = [f32; 3];

pub(crate) const BLACK: Rgb = [0.0; 3];

/// A channel at or under this value is black for the border detection.
const BORDER_BLACK: u8 = 20;

/// A border takes at most this share of a side.
const BORDER_MAX: f32 = 0.34;

/// A part of the image, in shares of its width and height, `x0 < x1`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Area {
    pub(crate) x0: f32,
    pub(crate) y0: f32,
    pub(crate) x1: f32,
    pub(crate) y1: f32,
}

/// The part of the image that holds the picture, in pixels, end exclusive.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Content {
    pub(crate) left: u32,
    pub(crate) top: u32,
    pub(crate) right: u32,
    pub(crate) bottom: u32,
}

impl Content {
    pub(crate) fn whole(image: &Image) -> Self {
        Self {
            left: 0,
            top: 0,
            right: image.width,
            bottom: image.height,
        }
    }
}

impl Content {
    /// Each edge moves toward `target` by at most `share` of the image side.
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        clippy::cast_precision_loss
    )]
    pub(crate) fn toward(self, target: Self, image: &Image, share: f32) -> Self {
        let step = |side: u32| ((side as f32 * share) as u32).max(1);
        let near = |at: u32, to: u32, by: u32| {
            if at < to {
                (at + by).min(to)
            } else {
                at.saturating_sub(by).max(to)
            }
        };
        let (sx, sy) = (step(image.width), step(image.height));
        Self {
            left: near(self.left, target.left, sx),
            top: near(self.top, target.top, sy),
            right: near(self.right, target.right, sx),
            bottom: near(self.bottom, target.bottom, sy),
        }
    }
}

fn pixel(image: &Image, x: u32, y: u32) -> [u8; 3] {
    let at = (y as usize * image.width as usize + x as usize) * 3;
    image
        .rgb
        .get(at..at + 3)
        .and_then(|rgb| <[u8; 3]>::try_from(rgb).ok())
        .unwrap_or([0; 3])
}

fn dark(image: &Image, x: u32, y: u32) -> bool {
    pixel(image, x, y).iter().all(|c| *c <= BORDER_BLACK)
}

/// The rows or the columns of black from one side. `line(i)` tells whether
/// line `i` from that side is black.
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss
)]
fn run(count: u32, line: impl Fn(u32) -> bool) -> u32 {
    let max = (count as f32 * BORDER_MAX) as u32;
    (0..max).take_while(|i| line(*i)).count() as u32
}

/// The picture inside the black bars. An image with a black middle row keeps
/// its whole area.
pub(crate) fn content(image: &Image) -> Content {
    let (w, h) = (image.width, image.height);
    if w == 0 || h == 0 || image.rgb.len() < (w as usize * h as usize * 3) {
        return Content::whole(image);
    }
    let row = |y: u32| (0..w).all(|x| dark(image, x, y));
    let col = |x: u32| (0..h).all(|y| dark(image, x, y));
    // A dark middle row is a dark scene, not a picture between bars.
    if row(h / 2) {
        return Content::whole(image);
    }
    let top = run(h, row);
    let bottom = run(h, |i| row(h - 1 - i));
    let left = run(w, col);
    let right = run(w, |i| col(w - 1 - i));
    if top + bottom >= h || left + right >= w {
        return Content::whole(image);
    }
    Content {
        left,
        top,
        right: w - right,
        bottom: h - bottom,
    }
}

/// The mean color of `area` within `content`. An area under one pixel takes
/// the pixel at its corner.
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss
)]
pub(crate) fn mean(image: &Image, content: Content, area: Area) -> Rgb {
    let width = content.right.saturating_sub(content.left);
    let height = content.bottom.saturating_sub(content.top);
    if width == 0 || height == 0 {
        return BLACK;
    }
    let start = |share: f32, size: u32| ((share * size as f32).floor() as u32).min(size - 1);
    let end = |share: f32, size: u32, from: u32| {
        ((share * size as f32).ceil() as u32).clamp(from + 1, size)
    };
    let (x0, y0) = (start(area.x0, width), start(area.y0, height));
    let (x1, y1) = (end(area.x1, width, x0), end(area.y1, height, y0));
    let (x0, x1) = (content.left + x0, content.left + x1);
    let (y0, y1) = (content.top + y0, content.top + y1);
    let mut sum = [0u32; 3];
    let mut count = 0u32;
    for y in y0..y1 {
        for x in x0..x1 {
            for (s, c) in sum.iter_mut().zip(pixel(image, x, y)) {
                *s += u32::from(c);
            }
            count += 1;
        }
    }
    let count = count.max(1) as f32;
    sum.map(|s| s as f32 / count)
}

/// Moves each channel away from the gray of the same luma. 1.0 changes
/// nothing.
pub(crate) fn saturate(color: Rgb, amount: f32) -> Rgb {
    let [r, g, b] = color;
    let gray = 0.299 * r + 0.587 * g + 0.114 * b;
    color.map(|c| (gray + (c - gray) * amount).clamp(0.0, 255.0))
}

/// `keep` is the share of `before` that stays, 0 to below 1.
pub(crate) fn smooth(before: Rgb, now: Rgb, keep: f32) -> Rgb {
    let mut out = now;
    for ((o, b), n) in out.iter_mut().zip(before).zip(now) {
        *o = b * keep + n * (1.0 - keep);
    }
    out
}

/// Scales by `level` (0 to 1) and rounds to bytes.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
pub(crate) fn to_bytes(color: Rgb, level: f32) -> [u8; 3] {
    color.map(|c| (c * level).round().clamp(0.0, 255.0) as u8)
}

pub(crate) fn from_bytes(color: [u8; 3]) -> Rgb {
    color.map(f32::from)
}

/// `a` to `b` by `t` from 0 to 1.
pub(crate) fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    smooth(b, a, t.clamp(0.0, 1.0))
}

pub(crate) fn scale(color: Rgb, k: f32) -> Rgb {
    color.map(|c| c * k)
}

pub(crate) fn hex(color: [u8; 3]) -> String {
    format!("#{:02x}{:02x}{:02x}", color[0], color[1], color[2])
}
