//! From the BGRA rows that a capture hands, to an RGB [`Image`] of the width
//! asked for. Each output pixel is the mean of the source pixels that it
//! covers, so a small detail of the screen still counts.

use super::Image;

/// Shrink a BGRA image of `width` by `height` pixels, with `pitch` bytes per
/// row, to `target` pixels wide. The height keeps the shape. An image that
/// is already narrower keeps its size. `None` where `bgra` is too short for
/// the size.
#[allow(clippy::cast_possible_truncation)]
pub(crate) fn shrink(
    bgra: &[u8],
    width: usize,
    height: usize,
    pitch: usize,
    target: u32,
) -> Option<Image> {
    if width == 0
        || height == 0
        || pitch < width * 4
        || bgra.len() < pitch * (height - 1) + width * 4
    {
        return None;
    }
    let out_w = (target as usize).clamp(1, width);
    let out_h = ((height * out_w + width / 2) / width).clamp(1, height);
    let mut rgb = Vec::with_capacity(out_w * out_h * 3);
    for oy in 0..out_h {
        let (y0, y1) = span(oy, out_h, height);
        for ox in 0..out_w {
            let (x0, x1) = span(ox, out_w, width);
            let mut sum = [0u32; 3];
            for y in y0..y1 {
                let row = bgra.get(y * pitch + x0 * 4..y * pitch + x1 * 4)?;
                for pixel in row.as_chunks::<4>().0 {
                    sum[0] += u32::from(pixel[2]);
                    sum[1] += u32::from(pixel[1]);
                    sum[2] += u32::from(pixel[0]);
                }
            }
            let area = ((y1 - y0) * (x1 - x0)) as u32;
            rgb.extend(sum.map(|channel| ((channel + area / 2) / area) as u8));
        }
    }
    Some(Image {
        width: out_w as u32,
        height: out_h as u32,
        rgb,
    })
}

/// The source pixels that output pixel `i` of `out` covers, out of `len`.
fn span(i: usize, out: usize, len: usize) -> (usize, usize) {
    let start = i * len / out;
    let end = ((i + 1) * len / out).max(start + 1).min(len);
    (start, end)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::cast_possible_truncation)]

    use super::*;

    /// A BGRA image with `pad` spare bytes at the end of each row.
    fn bgra(
        width: usize,
        height: usize,
        pad: usize,
        pixel: impl Fn(usize, usize) -> [u8; 3],
    ) -> Vec<u8> {
        let mut out = Vec::new();
        for y in 0..height {
            for x in 0..width {
                let [r, g, b] = pixel(x, y);
                out.extend([b, g, r, 255]);
            }
            out.extend(std::iter::repeat_n(0xEE, pad));
        }
        out
    }

    #[test]
    fn each_pixel_is_the_mean_of_its_block() {
        // 4 by 2: red 0 or 200 on alternate columns, green counts the row.
        let source = bgra(4, 2, 8, |x, y| {
            [if x % 2 == 0 { 0 } else { 200 }, (y * 100) as u8, 7]
        });
        let image = shrink(&source, 4, 2, 4 * 4 + 8, 2);
        assert_eq!(
            image,
            Some(Image {
                width: 2,
                height: 1,
                rgb: vec![100, 50, 7, 100, 50, 7],
            })
        );
    }

    #[test]
    fn the_height_keeps_the_shape_of_the_display() {
        let source = bgra(1920, 1080, 0, |_, _| [10, 20, 30]);
        let image = shrink(&source, 1920, 1080, 1920 * 4, 256);
        assert_eq!(
            image.as_ref().map(|i| (i.width, i.height)),
            Some((256, 144))
        );
        assert!(image.is_some_and(|i| i.rgb.as_chunks::<3>().0.iter().all(|p| *p == [10, 20, 30])));
    }

    #[test]
    fn a_narrow_image_keeps_its_size_and_turns_into_rgb() {
        let source = bgra(3, 1, 0, |x, _| [x as u8, 1, 2]);
        let image = shrink(&source, 3, 1, 12, 64);
        assert_eq!(image.map(|i| i.rgb), Some(vec![0, 1, 2, 1, 1, 2, 2, 1, 2]));
    }

    #[test]
    fn a_short_buffer_gives_none() {
        assert_eq!(shrink(&[0; 10], 4, 2, 16, 2), None);
    }
}
