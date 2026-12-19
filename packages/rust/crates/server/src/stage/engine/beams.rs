//! A pixel with a beam renders as samples along the beam. The brightest
//! sample gives the color of the pixel, so that an effect that crosses any
//! part of the beam lights the light.

use crate::stage::fx::Pixel;
use crate::stage::vec3::{add, len, mul, sub};

/// The gap between two samples of a beam, in metres.
const STEP: f64 = 0.25;
/// The samples of one beam, its light and its far end included.
const MOST: usize = 24;

/// The places of the samples of pixel `k`, from the light to the end of its
/// beam. With no `beams`, or with no end, the pixel alone.
pub(super) fn samples(pixel: &Pixel, beams: &[Option<[f64; 3]>], k: usize) -> Vec<[f64; 3]> {
    if beams.is_empty() {
        return vec![pixel.pos];
    }
    let Some(Some(end)) = beams.get(k).copied() else {
        return vec![pixel.pos];
    };
    let way = sub(end, pixel.pos);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let gaps = ((len(way) / STEP).ceil() as usize).clamp(1, MOST - 1);
    #[allow(clippy::cast_precision_loss)]
    (0..=gaps)
        .map(|k| add(pixel.pos, mul(way, k as f64 / gaps as f64)))
        .collect()
}

/// Writes into `to`, 3 values per pixel, the brightest sample of each pixel.
/// `owner` gives the pixel of each sample of `from`.
pub(super) fn reduce(owner: &[usize], from: &[f32], to: &mut [f32]) {
    to.fill(0.0);
    for (sample, &pixel) in from.as_chunks::<3>().0.iter().zip(owner) {
        let Some(best) = to.get_mut(3 * pixel..3 * pixel + 3) else {
            continue;
        };
        if sample.iter().sum::<f32>() > best.iter().sum::<f32>() {
            best.copy_from_slice(sample);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stage::fx::Kind;

    fn at(pos: [f64; 3]) -> Pixel {
        Pixel {
            pos,
            u: 0.5,
            h: 0.5,
            angle: 0.0,
            ring: 0,
            col: 0,
            kind: Kind::Strip,
            light: 0,
            seed: 0,
            level: false,
        }
    }

    #[test]
    fn a_beam_takes_a_sample_each_step_from_the_light_to_its_end() {
        let points = samples(&at([0.0, 0.0, 0.0]), &[Some([1.0, 0.0, 0.0])], 0);
        assert_eq!(points.len(), 5);
        assert_eq!(points.first(), Some(&[0.0, 0.0, 0.0]));
        assert_eq!(points.last(), Some(&[1.0, 0.0, 0.0]));
        assert_eq!(samples(&at([0.0, 0.0, 0.0]), &[], 0).len(), 1);
        assert_eq!(samples(&at([0.0, 0.0, 0.0]), &[None], 0).len(), 1);
        assert_eq!(
            samples(&at([0.0, 0.0, 0.0]), &[Some([40.0, 0.0, 0.0])], 0).len(),
            MOST
        );
    }

    #[test]
    fn a_pixel_takes_its_brightest_sample() {
        let from = [0.1, 0.1, 0.1, 0.0, 0.9, 0.0, 0.5, 0.0, 0.0];
        let mut to = [0.0; 6];
        reduce(&[0, 0, 1], &from, &mut to);
        assert_eq!(to, [0.0, 0.9, 0.0, 0.5, 0.0, 0.0]);
    }
}
