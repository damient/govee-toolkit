//! The expected values are the output of `room.mjs` of the proof of concept.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

use govee_toolkit_server::stage::fx::Kind;
use govee_toolkit_server::stage::{DeviceFacts, Floor, Placement, RoomLight, RoomPixels, Stage};

fn facts(native: u32) -> DeviceFacts {
    DeviceFacts {
        native_pixels: Some(native),
        ..DeviceFacts::default()
    }
}

fn parts() -> (Stage, Vec<RoomLight>) {
    let stage = Stage {
        room: "living-room".to_owned(),
        size: [4.0, 3.5, 2.5],
        outdoor: false,
        floor: Floor::Flat,
        objects: Vec::new(),
        lights: vec![
            Placement {
                device: "LAMP".to_owned(),
                position: Some([2.8, 2.2, 0.85]),
                up: Some([0.0, 0.0, 1.0]),
                facing: Some([0.0, 1.0, 0.0]),
                path: None,
                facings: None,
                along: None,
                free: false,
            },
            Placement {
                device: "STRIP".to_owned(),
                path: Some(vec![[1.5, 3.5, 0.0], [1.5, 3.25, 0.0], [2.0, 3.25, 0.0]]),
                ..Placement::default()
            },
            Placement {
                device: "BULB".to_owned(),
                position: Some([0.5, 0.5, 1.0]),
                ..Placement::default()
            },
            Placement {
                device: "POINT".to_owned(),
                position: Some([1.0, 1.0, 1.0]),
                ..Placement::default()
            },
        ],
    };
    let lamp = DeviceFacts {
        segment_grid: Some([11, 3]),
        snake: true,
        zone_0_top: true,
        ..facts(33)
    };
    let bulb = DeviceFacts {
        bulb: true,
        ..facts(1)
    };
    let lights = vec![
        RoomLight {
            device: "LAMP".to_owned(),
            facts: lamp,
        },
        RoomLight {
            device: "STRIP".to_owned(),
            facts: facts(10),
        },
        RoomLight {
            device: "BULB".to_owned(),
            facts: bulb,
        },
        RoomLight {
            device: "POINT".to_owned(),
            facts: facts(4),
        },
        RoomLight {
            device: "UNPLACED".to_owned(),
            facts: facts(4),
        },
    ];
    (stage, lights)
}

fn room() -> RoomPixels {
    let (stage, lights) = parts();
    RoomPixels::build(&stage, &lights)
}

type Expected = ([f64; 3], f64, f64, f64, u32, u32);

fn assert_pixel(room: &RoomPixels, light: usize, zone: usize, want: Expected) {
    let p = room.lights[light].pixels[zone];
    let close = |a: f64, b: f64| (a - b).abs() < 1e-5;
    let (pos, u, h, angle, ring, col) = want;
    assert!(
        p.pos.iter().zip(pos).all(|(a, b)| close(*a, b)),
        "{light}/{zone}: {:?} != {pos:?}",
        p.pos
    );
    assert!(
        close(p.u, u) && close(p.h, h) && close(p.angle, angle),
        "{light}/{zone}: {p:?}"
    );
    assert_eq!((p.ring, p.col), (ring, col), "{light}/{zone}");
}

#[test]
fn lamp_rings_follow_the_chain() {
    let r = room();
    assert_eq!(r.lights[0].kind, Kind::Lamp);
    assert_eq!(r.lights[0].pixels.len(), 33);
    for (zone, want) in [
        (
            0,
            (
                [2.8, 2.26, 1.083_333_3],
                0.666_666_7,
                0.833_333_3,
                0.0,
                2,
                0,
            ),
        ),
        (
            1,
            (
                [2.767_561_6, 2.250_475_2, 1.083_333_3],
                0.696_969_7,
                0.833_333_3,
                0.571_198_7,
                2,
                1,
            ),
        ),
        (
            10,
            (
                [2.832_438_4, 2.250_475_2, 1.083_333_3],
                0.969_697,
                0.833_333_3,
                5.711_986_6,
                2,
                10,
            ),
        ),
        (
            11,
            (
                [2.832_438_4, 2.250_475_2, 0.99],
                0.636_363_6,
                0.5,
                5.711_986_6,
                1,
                10,
            ),
        ),
        (
            12,
            (
                [2.854_578, 2.224_925, 0.99],
                0.606_060_6,
                0.5,
                5.140_788,
                1,
                9,
            ),
        ),
        (
            32,
            (
                [2.832_438_4, 2.250_475_2, 0.896_666_7],
                0.303_030_3,
                0.166_666_7,
                5.711_986_6,
                0,
                10,
            ),
        ),
    ] {
        assert_pixel(&r, 0, zone, want);
    }
}

#[test]
fn strip_spreads_along_its_path() {
    let r = room();
    assert_eq!(r.lights[1].kind, Kind::Strip);
    assert_eq!(r.lights[1].pixels.len(), 10);
    for (zone, want) in [
        (0, ([1.5, 3.4625, 0.0], 0.05, 0.5, 0.314_159_27, 0, 0)),
        (3, ([1.5125, 3.25, 0.0], 0.35, 0.5, 2.199_114_8, 0, 3)),
        (9, ([1.9625, 3.25, 0.0], 0.95, 0.5, 5.969_026, 0, 9)),
    ] {
        assert_pixel(&r, 1, zone, want);
    }
}

#[test]
fn bulb_and_point() {
    let r = room();
    assert_eq!(r.lights[2].kind, Kind::Bulb);
    assert_pixel(&r, 2, 0, ([0.5, 0.5, 1.0], 0.5, 0.5, 0.0, 0, 0));
    assert_eq!(r.lights[3].kind, Kind::Point);
    assert_pixel(&r, 3, 0, ([1.0, 1.0, 1.0], 0.125, 0.5, 0.0, 0, 0));
    assert_pixel(&r, 3, 3, ([1.0, 1.0, 1.0], 0.875, 0.5, 0.0, 0, 3));
}

#[test]
fn seeds_bounds_and_lights_without_a_place() {
    let r = room();
    assert_eq!(
        r.lights.len(),
        4,
        "a light without a placement has no pixel"
    );
    assert_eq!(r.len(), 33 + 10 + 1 + 4);
    for (i, p) in r.pixels().enumerate() {
        assert_eq!(p.seed as usize, i);
    }
    assert_eq!(r.lights[3].pixels[0].light, 3);
    let close = |a: [f64; 3], b: [f64; 3]| a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-5);
    assert!(close(r.bounds.lo, [0.5, 0.5, 0.0]));
    assert!(close(r.bounds.hi, [2.859_389_3, 3.4625, 1.083_333_3]));
    assert!(close(r.bounds.center, [1.679_694_6, 1.981_25, 0.541_666_7]));
    let json = serde_json::to_value(r.records()).unwrap_or_default();
    assert_eq!(json[44]["light"], "POINT");
    assert_eq!(json[44]["kind"], "point");
}

#[test]
fn the_layout_orders_the_lights() {
    let (stage, mut lights) = parts();
    lights.reverse();
    assert_eq!(RoomPixels::build(&stage, &lights), room());
}

#[test]
fn a_model_without_a_pixel_count_is_a_bulb() {
    let stage = Stage {
        lights: vec![Placement {
            device: "X".to_owned(),
            position: Some([1.0, 1.0, 1.0]),
            ..Placement::default()
        }],
        ..Stage::default()
    };
    let r = RoomPixels::build(
        &stage,
        &[RoomLight {
            device: "X".to_owned(),
            facts: DeviceFacts::default(),
        }],
    );
    assert_eq!(r.lights[0].kind, Kind::Bulb);
    assert_eq!(r.len(), 1);
}

#[test]
fn a_chain_puts_the_pixels_of_each_light_at_its_joint() {
    let joints = vec![
        [0.5, 1.0, 0.0],
        [2.5, 1.0, 0.0],
        [3.5, 2.0, 0.0],
        [3.5, 3.0, 1.0],
    ];
    let stage = Stage {
        lights: vec![Placement {
            device: "FLOOD".to_owned(),
            path: Some(joints.clone()),
            ..Placement::default()
        }],
        ..Stage::default()
    };
    let flood = DeviceFacts {
        units: Some(4),
        ..facts(8)
    };
    let r = RoomPixels::build(
        &stage,
        &[RoomLight {
            device: "FLOOD".to_owned(),
            facts: flood,
        }],
    );
    let at: Vec<[f64; 3]> = r.pixels().map(|p| p.pos).collect();
    let want: Vec<[f64; 3]> = joints.iter().flat_map(|j| [*j, *j]).collect();
    assert_eq!(at, want);
}

#[test]
fn a_chain_takes_one_front_per_joint() {
    let mut stage = Stage {
        room: "garden".to_owned(),
        size: [4.0, 4.0, 3.0],
        lights: vec![Placement {
            device: "FLOOD".to_owned(),
            path: Some(vec![[0.5, 1.0, 0.0], [1.5, 1.0, 0.0]]),
            facings: Some(vec![[0.0, 1.0, 0.0], [0.0, 0.7, 0.7]]),
            ..Placement::default()
        }],
        ..Stage::default()
    };
    assert_eq!(stage.check(), Ok(()));
    stage.lights[0].facings = Some(vec![[0.0, 1.0, 0.0]]);
    assert_eq!(stage.check().unwrap_err().path, "lights[0].facings");
    stage.lights[0].facings = Some(vec![[0.0, 1.0, 0.0], [0.0, 0.0, 0.0]]);
    assert_eq!(stage.check().unwrap_err().path, "lights[0].facings");
}

#[test]
fn a_piece_of_furniture_keeps_its_kind_and_options() {
    let text = r#"{"room":"den","size":[4,4,3],"objects":[
        {"id":"shelf-1","position":[0,0,0],"size":[0.8,0.3,1.8],"kind":"shelf","facing":[0,1,0],"levels":5},
        {"id":"tree-1","position":[2,2,0],"size":[0.8,0.8,2],"kind":"tree","leaves":false,"foliage":"cone","leaf":"needle","trunk":0.6},
        {"id":"ball-1","position":[1,1,0],"size":[0.5,0.5,0.5],"shape":"sphere"},
        {"id":"tube-1","position":[3,3,0],"size":[0.4,0.4,1],"shape":"cylinder","wall":0.05},
        {"id":"camera-1","position":[0,0,2],"size":[0.15,0.1,0.1],"kind":"camera","facing":[1,1,-0.5],"fov":50,"portrait":true}]}"#;
    let mut stage: Stage = serde_json::from_str(text).unwrap();
    assert_eq!(stage.check(), Ok(()));
    let back = serde_json::to_value(&stage).unwrap();
    assert_eq!(back["objects"][0]["kind"], "shelf");
    assert_eq!(back["objects"][0]["levels"], 5);
    assert_eq!(back["objects"][1]["kind"], "tree");
    assert_eq!(back["objects"][1]["leaves"], false);
    assert_eq!(back["objects"][1]["foliage"], "cone");
    assert_eq!(back["objects"][1]["leaf"], "needle");
    assert_eq!(back["objects"][1]["trunk"], 0.6);
    assert_eq!(back["objects"][2]["shape"], "sphere");
    assert_eq!(back["objects"][3]["wall"], 0.05);
    stage.objects[3].wall = Some(0.2);
    assert_eq!(stage.check().unwrap_err().path, "objects[3].wall");
    stage.objects[3].wall = Some(0.05);
    stage.objects[1].trunk = Some(2.5);
    assert_eq!(stage.check().unwrap_err().path, "objects[1].trunk");
    stage.objects[1].trunk = None;
    assert_eq!(back["objects"][4]["kind"], "camera");
    assert_eq!(back["objects"][4]["fov"], 50.0);
    assert_eq!(back["objects"][4]["portrait"], true);
    stage.objects[4].fov = Some(5.0);
    assert_eq!(stage.check().unwrap_err().path, "objects[4].fov");
    stage.objects[4].fov = None;
    stage.objects[0].levels = Some(0);
    assert_eq!(stage.check().unwrap_err().path, "objects[0].levels");
}
