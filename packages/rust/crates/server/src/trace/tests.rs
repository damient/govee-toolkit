#![allow(clippy::indexing_slicing, clippy::unwrap_used)]

use super::camera::{Anchor, Camera, Eye};
use super::geom::{V3, norm, sub};
use super::solve::{Ask, Fail, solve};

const SIZE_PX: [f64; 2] = [1200.0, 1600.0];
const FOCAL_35MM: f64 = 14.0;
const SIZE: V3 = [3.0, 3.5, 2.5];
const BED_POSITION: V3 = [0.7, 1.5, 0.0];
const BED_SIZE: V3 = [1.6, 2.0, 0.5];
const TRUE_EYE: Eye = Eye {
    eye: [2.2, 0.2, 1.6],
    forward: [-0.25, 1.0, -0.55],
};
const GUESS: Eye = Eye {
    eye: [2.0, 0.4, 1.4],
    forward: [-0.1, 1.0, -0.45],
};

/// The corners of the room and of the bed top, where the true camera sees them.
fn anchors(camera: &Camera) -> Vec<Anchor> {
    let [x, y, z] = SIZE;
    let [bx, by, bz] = BED_POSITION;
    let [sx, sy, sz] = BED_SIZE;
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

fn ask(camera: Eye, anchors: Vec<Anchor>) -> Ask {
    Ask {
        size: SIZE_PX,
        focal_35mm: FOCAL_35MM,
        camera,
        anchors,
    }
}

#[test]
fn the_anchors_fix_a_camera_block_that_is_off() {
    let truth = Camera::new(&TRUE_EYE, SIZE_PX, FOCAL_35MM);
    let result = solve(&ask(GUESS, anchors(&truth))).unwrap();
    assert!(result.error_px < 1.0, "{} px", result.error_px);
    let off = norm(sub(result.camera.eye, TRUE_EYE.eye));
    assert!(off < 0.03, "eye off by {off} m");
}

#[test]
fn fewer_than_four_anchors_keep_the_camera_block() {
    let truth = Camera::new(&TRUE_EYE, SIZE_PX, FOCAL_35MM);
    let three = anchors(&truth).into_iter().take(3).collect();
    let result = solve(&ask(GUESS, three)).unwrap();
    assert_eq!(result.camera.eye, GUESS.eye);
}

#[test]
fn six_anchors_or_more_fix_a_wrong_focal_length() {
    let truth = Camera::new(&TRUE_EYE, SIZE_PX, FOCAL_35MM);
    let anchors = anchors(&truth);
    assert!(anchors.len() >= 6, "{} anchors", anchors.len());
    let result = solve(&Ask {
        focal_35mm: 18.0,
        ..ask(TRUE_EYE, anchors)
    })
    .unwrap();
    assert!(
        (result.focal_35mm - FOCAL_35MM).abs() < 0.3,
        "{} mm",
        result.focal_35mm
    );
    assert!(result.error_px < 1.0, "{} px", result.error_px);
}

#[test]
fn a_photo_below_16_pixels_is_refused() {
    let result = solve(&Ask {
        size: [8.0, 8.0],
        ..ask(TRUE_EYE, Vec::new())
    });
    assert_eq!(
        result.unwrap_err(),
        Fail::Invalid("`size` must be 16 pixels or more")
    );
}
