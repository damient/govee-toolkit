//! A strip whose joints give their place along the light: `along` in
//! `stages.json`.

#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use govee_toolkit_server::stage::{DeviceFacts, Placement, RoomLight, RoomPixels, Stage};

fn stage(along: Option<Vec<f64>>) -> Stage {
    Stage {
        room: "bedroom".to_owned(),
        size: [4.0, 4.0, 3.0],
        lights: vec![Placement {
            device: "STRING".to_owned(),
            path: Some(vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [1.0, 3.0, 0.0]]),
            free: true,
            along,
            ..Placement::default()
        }],
        ..Stage::default()
    }
}

fn positions(stage: &Stage) -> Vec<[f64; 3]> {
    let light = RoomLight {
        device: "STRING".to_owned(),
        facts: DeviceFacts {
            native_pixels: Some(5),
            ..DeviceFacts::default()
        },
    };
    RoomPixels::build(stage, &[light])
        .pixels()
        .map(|p| p.pos)
        .collect()
}

#[test]
fn each_section_holds_its_share_of_the_pixels_whatever_its_length() {
    let at = positions(&stage(Some(vec![0.0, 0.5, 1.0])));
    let want = [
        [0.0, 0.0, 0.0],
        [0.5, 0.0, 0.0],
        [1.0, 0.0, 0.0],
        [1.0, 1.5, 0.0],
        [1.0, 3.0, 0.0],
    ];
    for (a, w) in at.iter().zip(want) {
        for k in 0..3 {
            assert!((a[k] - w[k]).abs() < 1e-9, "{at:?}");
        }
    }
}

#[test]
fn without_places_the_pixels_spread_over_the_length() {
    let at = positions(&stage(None));
    assert!((at[0][0] - 0.4).abs() < 1e-9, "{at:?}");
    assert!((at[2][1] - 1.0).abs() < 1e-9, "{at:?}");
}

#[test]
fn the_places_follow_the_joints_in_order() {
    assert_eq!(stage(Some(vec![0.0, 0.5, 1.0])).check(), Ok(()));
    for bad in [vec![0.0, 1.0], vec![0.0, 0.7, 0.5], vec![0.0, 0.5, 1.2]] {
        assert_eq!(
            stage(Some(bad)).check().unwrap_err().path,
            "lights[0].along"
        );
    }
}
