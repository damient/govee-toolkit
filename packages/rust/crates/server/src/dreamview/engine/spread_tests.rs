#![allow(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::cast_precision_loss
)]

use super::spread::{STRIP_ZONES, Spread, TURN_BEATS};
use crate::dreamview::color::Rgb;
use crate::dreamview::screen::Target;
use crate::dreamview::settings::Direction;
use crate::stage::fx::{Kind, Pixel};
use crate::stage::{LightPixels, RoomPixels};

fn light(device: &str, points: &[[f64; 3]]) -> LightPixels {
    let pixels = points
        .iter()
        .map(|pos| Pixel {
            pos: *pos,
            u: 0.0,
            h: 0.5,
            angle: 0.0,
            ring: 0,
            col: 0,
            kind: Kind::Strip,
            light: 0,
            seed: 0,
        })
        .collect();
    LightPixels {
        device: device.to_owned(),
        kind: Kind::Strip,
        pixels,
    }
}

/// One light of one zone at each point, named `L0`, `L1`, ...
fn lamps(points: &[[f64; 3]]) -> (RoomPixels, Vec<Target>) {
    let lights = points
        .iter()
        .enumerate()
        .map(|(i, at)| light(&format!("L{i}"), &[*at]))
        .collect();
    let targets = (0..points.len())
        .map(|i| Target {
            device: format!("L{i}"),
            zones: 1,
        })
        .collect();
    (RoomPixels::from_lights(lights), targets)
}

/// The red of each zone of the strip is its index.
fn strip() -> Vec<Rgb> {
    (0..STRIP_ZONES).map(|at| [at as f32, 0.0, 0.0]).collect()
}

/// The strip zone of each one-zone light.
fn zones(spread: &Spread, count: usize) -> Vec<f32> {
    (0..count)
        .map(|i| spread.colors(&strip(), i)[0][0])
        .collect()
}

#[test]
fn width_depth_and_height_follow_the_axes_of_the_layout() {
    let (room, mut targets) = lamps(&[[0.0, 3.0, 0.0], [2.0, 1.0, 1.0], [4.0, 0.0, 2.0]]);
    let width = Spread::room(&room, Direction::Width, &targets, false);
    assert_eq!(zones(&width, 3), vec![0.0, 16.0, 31.0]);
    let depth = Spread::room(&room, Direction::Depth, &targets, false);
    assert_eq!(zones(&depth, 3), vec![31.0, 10.0, 0.0]);
    let height = Spread::room(&room, Direction::Height, &targets, false);
    assert_eq!(zones(&height, 3), vec![0.0, 16.0, 31.0]);
    // A light that the layout does not place stays black.
    targets.push(Target {
        device: "DD".to_owned(),
        zones: 2,
    });
    let width = Spread::room(&room, Direction::Width, &targets, false);
    assert_eq!(width.colors(&strip(), 3), vec![[0.0; 3]; 2]);
    assert_eq!(width.colors(&strip(), 4), Vec::<Rgb>::new());
}

#[test]
fn radius_starts_at_the_center_and_around_turns_about_it() {
    let (room, targets) = lamps(&[
        [2.0, 2.0, 1.0],
        [4.0, 2.0, 1.0],
        [2.0, 4.0, 1.0],
        [0.0, 2.0, 1.0],
        [2.0, 0.0, 1.0],
    ]);
    let radius = Spread::room(&room, Direction::Radius, &targets, false);
    assert_eq!(radius.zones(), 15);
    assert_eq!(zones(&radius, 5), vec![0.0, 14.0, 14.0, 14.0, 14.0]);
    let around = Spread::room(&room, Direction::Around, &targets, false);
    assert_eq!(around.zones(), STRIP_ZONES);
    assert_eq!(zones(&around, 5)[1..], [0.0, 8.0, 16.0, 24.0]);
}

#[test]
fn auto_takes_the_line_that_the_lights_suit() {
    let row = lamps(&[[0.0, 1.0, 1.0], [2.0, 1.2, 1.0], [4.0, 1.0, 1.4]]);
    let auto = Spread::room(&row.0, Direction::Auto, &row.1, false);
    assert_eq!(auto, Spread::room(&row.0, Direction::Width, &row.1, false));
    let stack = lamps(&[[1.0, 1.0, 0.0], [1.2, 1.0, 1.0], [1.0, 1.1, 2.0]]);
    let auto = Spread::room(&stack.0, Direction::Auto, &stack.1, false);
    assert_eq!(
        auto,
        Spread::room(&stack.0, Direction::Height, &stack.1, false)
    );
    let ring = lamps(&[
        [0.0, 0.0, 1.0],
        [3.0, 0.0, 1.0],
        [3.0, 3.0, 1.0],
        [0.0, 3.0, 1.0],
    ]);
    let auto = Spread::room(&ring.0, Direction::Auto, &ring.1, false);
    assert_eq!(
        auto,
        Spread::room(&ring.0, Direction::Around, &ring.1, false)
    );
}

#[test]
fn random_turns_to_another_line_after_its_beats() {
    // Every light at one height: the height does not separate them.
    let (room, targets) = lamps(&[[0.0, 0.0, 1.0], [4.0, 1.0, 1.0], [1.0, 3.0, 1.0]]);
    let mut spread = Spread::room(&room, Direction::Random, &targets, false);
    let mut shown = zones(&spread, 3);
    for beats in (0..320).step_by(8) {
        spread.turn(beats);
        let now = zones(&spread, 3);
        if beats > 0 && beats % TURN_BEATS == 0 {
            assert_ne!(now, shown, "beat {beats}");
        } else {
            assert_eq!(now, shown, "beat {beats}");
        }
        // The height would give every light the middle zone.
        assert_ne!(now, vec![16.0; 3]);
        shown = now;
    }
}

#[test]
fn a_zone_takes_the_mean_place_of_its_pixels_and_one_place_takes_the_middle() {
    let room = RoomPixels::from_lights(vec![light(
        "AA",
        &[
            [0.0, 1.0, 1.0],
            [1.0, 1.0, 1.0],
            [3.0, 1.0, 1.0],
            [4.0, 1.0, 1.0],
        ],
    )]);
    let target = Target {
        device: "AA".to_owned(),
        zones: 2,
    };
    let spread = Spread::room(&room, Direction::Width, &[target], false);
    assert_eq!(spread.colors(&strip(), 0), vec![[0.0; 3], [31.0, 0.0, 0.0]]);
    let (flat, targets) = lamps(&[[2.0, 1.0, 1.0]]);
    let spread = Spread::room(&flat, Direction::Height, &targets, false);
    assert_eq!(zones(&spread, 1), vec![16.0]);
}

#[test]
fn by_light_gives_one_zone_per_light_and_a_strip_follows_the_nearest_light() {
    let lights = vec![
        light("L0", &[[0.0, 1.0, 1.0]]),
        light("L1", &[[4.0, 1.0, 1.0]]),
        light("L2", &[[2.0, 1.0, 1.0]]),
        light("L3", &[[2.0, 1.5, 1.0]]),
        light("RR", &[[0.2, 0.0, 1.0], [1.8, 0.0, 1.0], [3.9, 0.0, 1.0]]),
    ];
    let mut targets: Vec<Target> = (0..4)
        .map(|i| Target {
            device: format!("L{i}"),
            zones: 1,
        })
        .collect();
    targets.push(Target {
        device: "RR".to_owned(),
        zones: 3,
    });
    let room = RoomPixels::from_lights(lights);
    let spread = Spread::room(&room, Direction::Width, &targets, true);
    // L2 and L3 stand at one width: they share a zone. Each zone of the
    // strip RR takes the zone of the nearest light.
    assert_eq!(spread.zones(), 3);
    assert_eq!(zones(&spread, 4), vec![0.0, 2.0, 1.0, 1.0]);
    let strip_zones: Vec<f32> = spread.colors(&strip(), 4).iter().map(|c| c[0]).collect();
    assert_eq!(strip_zones, vec![0.0, 1.0, 2.0]);
    // A strip alone gives each of its zones a zone of the strip.
    let alone = RoomPixels::from_lights(vec![light(
        "RR",
        &[[0.0, 0.0, 1.0], [2.0, 0.0, 1.0], [4.0, 0.0, 1.0]],
    )]);
    let spread = Spread::room(&alone, Direction::Width, &targets[4..], true);
    assert_eq!(spread.zones(), 3);
}
