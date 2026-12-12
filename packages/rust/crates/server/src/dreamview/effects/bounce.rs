//! Bounce: bright spots bounce from end to end over a palette gradient. A
//! beat makes them fast, and they slow down until the next beat.

use super::{Cx, Fx};
use crate::dreamview::color::{BLACK, Rgb};
use crate::dreamview::effects::shade;

/// The brightness of the zones that no spot lights, 0 to 255.
const BACKGROUND: f32 = 25.0;

/// The heads of the spots, and the brightness of a spot from its head back,
/// 0 to 255.
fn spots(zones: usize) -> (Vec<isize>, Vec<f32>) {
    const THREE: [f32; 3] = [255.0, 150.0, 50.0];
    const FIVE: [f32; 5] = [255.0, 200.0, 150.0, 95.0, 50.0];
    let (heads, shape): (&[isize], &[f32]) = match zones {
        0..=5 => (&[0], &[255.0]),
        6..=10 => (&[2], &THREE),
        11..=14 => (&[4], &FIVE),
        15..=19 => (&[2, 7], &THREE),
        20..=24 => (&[2, 7, 13], &THREE),
        25..=34 => (&[4, 16], &FIVE),
        35..=54 => (&[4, 16, 28], &FIVE),
        55..=74 => (
            &[6, 26, 45],
            &[255.0, 220.0, 180.0, 150.0, 110.0, 90.0, 50.0],
        ),
        75..=94 => (
            &[8, 35, 60],
            &[255.0, 230.0, 205.0, 180.0, 150.0, 130.0, 100.0, 80.0, 50.0],
        ),
        95..=110 => (
            &[9, 45, 78],
            &[
                255.0, 235.0, 215.0, 190.0, 165.0, 140.0, 120.0, 100.0, 75.0, 50.0,
            ],
        ),
        _ => {
            let (length, third) = (zones / 10, zones / 3);
            let first = isize::try_from(length).unwrap_or(1) - 1;
            let step = isize::try_from(third).unwrap_or(1);
            #[allow(clippy::cast_precision_loss)]
            let shape = (0..length)
                .map(|at| (255.0 - at as f32 * 205.0 / length as f32).max(50.0))
                .collect();
            return (vec![first, first + step, first + 2 * step], shape);
        }
    };
    (heads.to_vec(), shape.to_vec())
}

#[derive(Debug)]
pub(crate) struct Bounce {
    heads: Vec<isize>,
    shape: Vec<f32>,
    forward: bool,
    /// The gradient entry of each zone.
    entries: Vec<usize>,
    /// The first gradient entry of the next page.
    page: usize,
    wait: f32,
}

impl Bounce {
    pub(crate) fn new(zones: usize) -> Self {
        let (heads, shape) = spots(zones);
        Self {
            heads,
            shape,
            forward: true,
            entries: (0..zones).collect(),
            page: zones,
            wait: 90.0,
        }
    }

    fn per(zones: usize) -> usize {
        if zones < 11 { zones } else { zones / 2 }
    }
}

impl Fx for Bounce {
    fn step(&mut self, cx: &mut Cx<'_>) -> f32 {
        self.wait = if cx.take().is_some() {
            1.0
        } else {
            (self.wait + 5.0).min(90.0)
        };
        let zones = cx.zones;
        let mut light = vec![BACKGROUND; zones];
        for head in &self.heads {
            for (back, value) in self.shape.iter().enumerate() {
                let back = isize::try_from(back).unwrap_or(0);
                let zone = if self.forward {
                    head - back
                } else {
                    head + back
                };
                if let Some(slot) = usize::try_from(zone).ok().and_then(|z| light.get_mut(z)) {
                    *slot = *value;
                }
            }
        }
        let length = isize::try_from(self.shape.len()).unwrap_or(1);
        let end = isize::try_from(zones).unwrap_or(0) + 2;
        if self.forward {
            if self.heads.last().is_some_and(|head| *head >= end) {
                self.forward = false;
                self.heads.iter_mut().for_each(|head| *head -= length - 1);
            } else {
                self.heads.iter_mut().for_each(|head| *head += 1);
            }
        } else if self.heads.first().is_some_and(|head| *head <= -2) {
            self.forward = true;
            self.heads.iter_mut().for_each(|head| *head += length - 1);
        } else {
            self.heads.iter_mut().for_each(|head| *head -= 1);
        }
        let table = cx.look.table(Self::per(zones));
        let size = table.len().max(1);
        if self.heads.first() == Some(&0) {
            for (zone, entry) in self.entries.iter_mut().enumerate() {
                *entry = (self.page + zone) % size;
            }
            self.page = (self.page + zones) % size;
        }
        let colors: Vec<Rgb> = self
            .entries
            .iter()
            .zip(&light)
            .map(|(entry, value)| {
                let color = table.get(entry % size).copied().unwrap_or(BLACK);
                shade(color, value / 255.0)
            })
            .collect();
        cx.draw(colors);
        self.wait
    }
}
