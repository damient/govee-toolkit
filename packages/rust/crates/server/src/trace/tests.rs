#![allow(
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    clippy::cast_sign_loss
)]

use super::camera::{Anchor, Camera, Eye};
use super::detect::{Params, Rgb, detect};
use super::geom::{V3, along, norm, sub};
use super::room::{Block, Room};
use super::solve::{Ask, solve};
use super::{Mark, hue};

const W: usize = 1200;
const H: usize = 1600;
const FOCAL_35MM: f64 = 14.0;
const LEDS: u32 = 200;
const SIZE: V3 = [3.0, 3.5, 2.5];
const BED: Block = Block {
    position: [0.7, 1.5, 0.0],
    size: [1.6, 2.0, 0.5],
};
const TRUE_EYE: Eye = Eye {
    eye: [2.2, 0.2, 1.6],
    forward: [-0.25, 1.0, -0.55],
};

fn rgb(hue: f64) -> [u8; 3] {
    let h = hue / 60.0;
    let x = 1.0 - (h % 2.0 - 1.0).abs();
    let (r, g, b) = match h as u8 {
        0 => (1.0, x, 0.0),
        1 => (x, 1.0, 0.0),
        2 => (0.0, 1.0, x),
        3 => (0.0, x, 1.0),
        4 => (x, 0.0, 1.0),
        _ => (1.0, 0.0, x),
    };
    [r, g, b].map(|c: f64| (c * 255.0) as u8)
}

fn room() -> Room {
    Room {
        size: SIZE,
        outdoor: false,
        blocks: vec![BED],
    }
}

/// A light that waves across the top of the bed, then climbs the back wall.
fn light() -> Vec<V3> {
    let mut line: Vec<V3> = (0..=40)
        .map(|i| {
            let s = f64::from(i) / 40.0;
            [0.9 + 1.2 * s, 2.0 + 0.4 * (s * 9.0).sin().abs(), 0.5]
        })
        .collect();
    line.extend((0..=20).map(|i| {
        let s = f64::from(i) / 20.0;
        [2.1 - 1.0 * s, 3.5, 0.5 + 1.2 * s]
    }));
    let at: Vec<f64> = (0..LEDS)
        .map(|k| f64::from(k) / f64::from(LEDS - 1))
        .collect();
    along(&line, &at)
}

/// A dark photo with one disc per LED, as the camera sees it.
fn photo(leds: &[V3], camera: &Camera) -> Rgb {
    let mut state = 7_u64;
    let mut noise = move || {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        ((state >> 33) % 24) as u8
    };
    let mut data: Vec<u8> = (0..W * H * 3).map(|_| 10 + noise()).collect();
    for (k, led) in leds.iter().enumerate() {
        let Some([px, py]) = camera.project(*led) else {
            continue;
        };
        let color = rgb(hue(k as u32, LEDS));
        for dy in -2_i32..=2 {
            for dx in -2_i32..=2 {
                if dx * dx + dy * dy > 5 {
                    continue;
                }
                let (u, v) = (
                    (px.round() as i64) + i64::from(dx),
                    (py.round() as i64) + i64::from(dy),
                );
                if u < 0 || v < 0 || u >= W as i64 || v >= H as i64 {
                    continue;
                }
                let i = (v as usize * W + u as usize) * 3;
                data[i..i + 3].copy_from_slice(&color);
            }
        }
    }
    Rgb {
        width: W,
        height: H,
        data,
    }
}

fn params() -> Params {
    Params {
        value_min: 0.4,
        saturation_min: 0.4,
        zones: LEDS,
        contrast_min: 0.1,
    }
}

const SIZE_PX: [f64; 2] = [W as f64, H as f64];

/// The corners of the room and of the bed top, where the true camera sees them.
fn anchors(camera: &Camera) -> Vec<Anchor> {
    let [x, y, z] = SIZE;
    let [bx, by, bz] = BED.position;
    let [sx, sy, sz] = BED.size;
    [
        [0.0, y, 0.0],
        [x, y, 0.0],
        [0.0, y, z],
        [x, y, z],
        [bx, by, bz + sz],
        [bx + sx, by, bz + sz],
        [bx, by + sy, bz + sz],
    ]
    .into_iter()
    .filter_map(|room| {
        Some(Anchor {
            room,
            px: camera.project(room)?,
        })
    })
    .collect()
}

/// The mean distance from each joint to the nearest point of the light.
fn off(path: &[V3], leds: &[V3]) -> f64 {
    path.iter()
        .map(|p| {
            leds.iter()
                .map(|l| norm(sub(*p, *l)))
                .fold(f64::INFINITY, f64::min)
        })
        .sum::<f64>()
        / path.len() as f64
}

fn ask(spots: Vec<Mark>, camera: Eye, anchors: Vec<Anchor>) -> Ask {
    Ask {
        spots,
        size: SIZE_PX,
        focal_35mm: FOCAL_35MM,
        camera,
        anchors,
        room: room(),
        leds: Some(LEDS),
    }
}

#[test]
fn the_light_comes_back_from_the_true_pose() {
    let leds = light();
    let truth = Camera::new(&TRUE_EYE, SIZE_PX, FOCAL_35MM);
    let spots = detect(&photo(&leds, &truth), &params());
    let result = solve(&ask(spots, TRUE_EYE, Vec::new())).unwrap();
    assert!(result.path.len() > 20, "{} joints", result.path.len());
    let off = off(&result.path, &leds);
    assert!(off < 0.03, "off by {off} m");
}

#[test]
fn the_anchors_fix_a_camera_block_that_is_off() {
    let leds = light();
    let truth = Camera::new(&TRUE_EYE, SIZE_PX, FOCAL_35MM);
    let spots = detect(&photo(&leds, &truth), &params());
    let guess = Eye {
        eye: [2.0, 0.4, 1.4],
        forward: [-0.1, 1.0, -0.45],
    };
    let wrong = solve(&ask(spots.clone(), guess, Vec::new())).unwrap();
    let result = solve(&ask(spots, guess, anchors(&truth))).unwrap();
    assert!(result.error_px < 1.0, "{} px", result.error_px);
    let (before, after) = (off(&wrong.path, &leds), off(&result.path, &leds));
    assert!(
        after < 0.03 && after < before,
        "off by {before} m, then {after} m"
    );
}

#[test]
fn too_few_leds_give_no_path() {
    let spots: Vec<Mark> = (0..5)
        .map(|k| [600.0 + f64::from(k) * 40.0, 900.0, f64::from(k) / 4.0])
        .collect();
    let result = solve(&ask(spots, TRUE_EYE, Vec::new())).unwrap();
    assert_eq!(result.path, Vec::<V3>::new());
}

#[test]
fn a_white_lamp_is_not_a_spot() {
    let image = Rgb {
        width: 64,
        height: 64,
        data: vec![250; 64 * 64 * 3],
    };
    let params = Params {
        zones: 10,
        ..params()
    };
    assert_eq!(detect(&image, &params), Vec::<Mark>::new());
}

#[test]
fn six_anchors_or_more_fix_a_wrong_focal_length() {
    let leds = light();
    let truth = Camera::new(&TRUE_EYE, SIZE_PX, FOCAL_35MM);
    let spots = detect(&photo(&leds, &truth), &params());
    let anchors = anchors(&truth);
    assert!(anchors.len() >= 6, "{} anchors", anchors.len());
    let result = solve(&Ask {
        focal_35mm: 18.0,
        ..ask(spots, TRUE_EYE, anchors)
    })
    .unwrap();
    assert!(
        (result.focal_35mm - FOCAL_35MM).abs() < 0.3,
        "{} mm",
        result.focal_35mm
    );
    assert!(result.error_px < 1.0, "{} px", result.error_px);
}
