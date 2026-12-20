#![allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::float_cmp)]

use super::color::{Content, content, saturate, smooth, to_bytes};
use super::screen::{Axis, Mapper, ScreenBox, Target, default_screen, project};
use super::settings::{Cell, Grid};
use super::source::Image;
use super::stub::gradient;
use crate::stage::fx::{Bounds, Kind, Pixel};
use crate::stage::{LightPixels, RoomPixels};

fn target(device: &str, zones: usize) -> Target {
    Target {
        device: device.to_owned(),
        zones,
    }
}

fn cell(col: u32, row: u32, from: u32, to: u32) -> Cell {
    Cell {
        col,
        row,
        device: "AA".to_owned(),
        from,
        to,
    }
}

#[test]
fn a_grid_zone_takes_the_mean_of_its_cells_and_an_unfed_zone_is_black() {
    let image = gradient(160, 90);
    let grid = Grid {
        cols: 16,
        rows: 9,
        cells: vec![
            cell(0, 0, 0, 0),
            cell(15, 0, 1, 1),
            cell(15, 8, 2, 2),
            cell(0, 0, 3, 3),
            cell(15, 0, 3, 3),
            cell(15, 0, 9, 12),
        ],
    };
    let mapper = Mapper::grid(&grid, &[target("AA", 5)]);
    let zones = mapper.colors(&image, Content::whole(&image), 0);
    assert_eq!(zones.len(), 5);
    assert!(zones[0][0] < 20.0 && zones[0][2] < 20.0, "{:?}", zones[0]);
    assert!(zones[1][0] > 240.0 && zones[1][2] < 20.0, "{:?}", zones[1]);
    assert!(zones[2][0] > 240.0 && zones[2][2] > 230.0, "{:?}", zones[2]);
    let mid = f32::midpoint(zones[0][0], zones[1][0]);
    assert!((zones[3][0] - mid).abs() < 0.01, "{:?}", zones[3]);
    assert_eq!(zones[4], [0.0; 3]);
    assert_eq!(
        mapper.colors(&image, Content::whole(&image), 1),
        Vec::<[f32; 3]>::new()
    );
}

#[test]
fn a_cell_of_another_light_feeds_that_light_alone() {
    let image = gradient(160, 90);
    let mut other = cell(15, 0, 0, 1);
    other.device = "BB".to_owned();
    let grid = Grid {
        cols: 16,
        rows: 9,
        cells: vec![other],
    };
    let mapper = Mapper::grid(&grid, &[target("AA", 2), target("BB", 2)]);
    let whole = Content::whole(&image);
    assert_eq!(mapper.colors(&image, whole, 0), vec![[0.0; 3]; 2]);
    assert!(mapper.colors(&image, whole, 1).iter().all(|c| c[0] > 240.0));
}

fn letterbox() -> Image {
    let mut image = gradient(40, 30);
    for y in 0..30 {
        for x in 0..40 {
            if !(5..25).contains(&y) || x < 3 {
                let at = (y * 40 + x) * 3;
                image.rgb[at..at + 3].copy_from_slice(&[4, 4, 4]);
            }
        }
    }
    image
}

#[test]
fn the_black_bars_leave_the_picture_and_a_black_image_keeps_its_area() {
    let image = letterbox();
    let found = content(&image);
    assert_eq!(
        found,
        Content {
            left: 3,
            top: 5,
            right: 40,
            bottom: 25,
        }
    );
    let black = Image {
        width: 8,
        height: 8,
        rgb: vec![0; 8 * 8 * 3],
    };
    assert_eq!(content(&black), Content::whole(&black));
}

#[test]
fn a_border_takes_at_most_a_third_of_a_side() {
    let mut image = gradient(30, 30);
    for y in 0..13 {
        for x in 0..30 {
            let at = (y * 30 + x) * 3;
            image.rgb[at..at + 3].copy_from_slice(&[0, 0, 0]);
        }
    }
    assert_eq!(content(&image).top, 10);
}

#[test]
fn the_grid_reads_inside_the_bars() {
    let image = letterbox();
    let grid = Grid {
        cols: 1,
        rows: 1,
        cells: vec![cell(0, 0, 0, 0)],
    };
    let mapper = Mapper::grid(&grid, &[target("AA", 1)]);
    let with_bars = mapper.colors(&image, Content::whole(&image), 0)[0];
    let without = mapper.colors(&image, content(&image), 0)[0];
    assert!(without[0] > with_bars[0] && without[2] > with_bars[2]);
}

fn bounds() -> Bounds {
    Bounds {
        lo: [0.0, 0.0, 0.0],
        hi: [4.0, 2.0, 2.0],
        center: [2.0, 1.0, 1.0],
    }
}

/// A screen that faces the middle of `bounds()`.
fn screen(position: [f64; 3], size: [f64; 2], axis: Axis) -> ScreenBox {
    let [cx, cy, _] = bounds().center;
    let (middle, at) = match axis {
        Axis::X => (cy, position[1]),
        Axis::Y => (cx, position[0]),
    };
    ScreenBox {
        position,
        size,
        axis,
        front: if middle >= at { 1.0 } else { -1.0 },
    }
}

#[test]
fn a_point_projects_on_the_screen_that_the_viewer_faces() {
    let pos = [1.0, 0.5, 1.5];
    let close = |(u, v): (f32, f32), want: (f32, f32)| {
        assert!(
            (u - want.0).abs() < 1e-6 && (v - want.1).abs() < 1e-6,
            "{u} {v}"
        );
    };
    let north = screen([2.0, 2.0, 1.0], [4.0, 2.0], Axis::X);
    close(project(pos, &north), (0.25, 0.25));
    let south = screen([2.0, 0.0, 1.0], [4.0, 2.0], Axis::X);
    close(project(pos, &south), (0.75, 0.25));
    let east = screen([4.0, 1.0, 1.0], [2.0, 2.0], Axis::Y);
    close(project(pos, &east), (0.75, 0.25));
    let west = screen([0.0, 1.0, 1.0], [2.0, 2.0], Axis::Y);
    close(project(pos, &west), (0.25, 0.25));
    close(project([-9.0, 0.5, 9.0], &north), (0.0, 0.0));
}

#[test]
fn the_screen_block_of_a_stage_gives_its_center_and_width() {
    use crate::stage::{Floor, ObjectKind, Stage, StageObject};
    let block = |kind, size| StageObject {
        id: "tv".to_owned(),
        label: String::new(),
        color: String::new(),
        position: [1.0, 0.0, 1.0],
        size,
        kind,
        facing: None,
        levels: None,
        leaves: None,
        foliage: None,
        leaf: None,
        shape: None,
        wall: None,
        trunk: None,
        fov: None,
        portrait: None,
    };
    let mut stage = Stage {
        room: "room-1".to_owned(),
        size: [4.0, 3.0, 2.5],
        outdoor: false,
        floor: Floor::Flat,
        objects: vec![block(ObjectKind::Block, [1.2, 0.04, 0.7])],
        lights: Vec::new(),
    };
    assert_eq!(ScreenBox::of(&stage), None);
    stage.objects = vec![block(ObjectKind::Screen, [1.2, 0.04, 0.7])];
    let found = ScreenBox::of(&stage).unwrap();
    assert_eq!(found.axis, Axis::X);
    assert_eq!(found.size, [1.2, 0.7]);
    assert!((found.position[0] - 1.6).abs() < 1e-9 && (found.position[2] - 1.35).abs() < 1e-9);
    // On the wall at y = 0, the front faces the far end of y.
    assert_eq!(found.front, 1.0);
    stage.objects = vec![block(ObjectKind::Screen, [0.04, 1.2, 0.7])];
    let turned = ScreenBox::of(&stage).unwrap();
    assert_eq!(turned.axis, Axis::Y);
    // At x = 1.02, before the middle of the room at x = 2: the front faces the
    // far end of x.
    assert_eq!(turned.front, 1.0);
}

#[test]
fn the_default_screen_stands_on_the_wall_at_y_0() {
    let found = default_screen(&bounds());
    assert_eq!(found.position, [2.0, 0.0, 1.0]);
    assert_eq!(found.size, [1.2, 0.7]);
    assert_eq!(found.axis, Axis::X);
    assert_eq!(found.front, 1.0);
}

fn strip(device: &str, points: &[[f64; 3]]) -> LightPixels {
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
            level: false,
        })
        .collect();
    LightPixels {
        device: device.to_owned(),
        kind: Kind::Strip,
        pixels,
        beams: Vec::new(),
    }
}

#[test]
fn a_room_zone_samples_the_screen_where_its_pixels_project() {
    let room = RoomPixels::from_lights(vec![strip(
        "AA",
        &[
            [0.0, 1.0, 0.0],
            [1.0, 1.0, 0.0],
            [3.0, 1.0, 2.0],
            [4.0, 1.0, 2.0],
        ],
    )]);
    let map = Some(screen([2.0, 2.0, 1.0], [4.0, 2.0], Axis::X));
    let image = gradient(160, 90);
    let whole = Content::whole(&image);
    let mapper = Mapper::room(&room, map, &[target("AA", 2), target("CC", 3)]);
    let zones = mapper.colors(&image, whole, 0);
    assert!(zones[0][0] < 60.0 && zones[0][2] > 200.0, "{:?}", zones[0]);
    assert!(zones[1][0] > 200.0 && zones[1][2] < 60.0, "{:?}", zones[1]);
    assert_eq!(mapper.colors(&image, whole, 1), vec![[0.0; 3]; 3]);
    // A screen on the other wall: the viewer turns round.
    let mirrored = Some(screen([2.0, 0.0, 1.0], [4.0, 2.0], Axis::X));
    let flipped = Mapper::room(&room, mirrored, &[target("AA", 2)]);
    let zones = flipped.colors(&image, whole, 0);
    assert!(zones[0][0] > 200.0 && zones[1][0] < 60.0);
}

#[test]
fn a_light_with_more_zones_than_pixels_repeats_its_pixels() {
    let room = RoomPixels::from_lights(vec![strip("AA", &[[0.0, 0.0, 0.0], [4.0, 0.0, 2.0]])]);
    let map = Some(screen([2.0, 2.0, 1.0], [4.0, 2.0], Axis::X));
    let image = gradient(160, 90);
    let zones =
        Mapper::room(&room, map, &[target("AA", 4)]).colors(&image, Content::whole(&image), 0);
    assert_eq!(zones[0], zones[1]);
    assert_eq!(zones[2], zones[3]);
    assert_ne!(zones[0], zones[3]);
}

#[test]
fn saturation_moves_away_from_gray_and_smoothing_keeps_fractions() {
    assert_eq!(saturate([100.0, 100.0, 100.0], 2.0), [100.0, 100.0, 100.0]);
    let boosted = saturate([200.0, 100.0, 100.0], 1.5);
    assert!(boosted[0] > 200.0 && boosted[1] < 100.0);
    assert_eq!(saturate([255.0, 0.0, 0.0], 2.0)[0], 255.0);
    let half = smooth([0.0; 3], [1.0, 0.0, 0.0], 0.5);
    assert!((half[0] - 0.5).abs() < 1e-6);
    assert_eq!(to_bytes(half, 1.0), [1, 0, 0]);
    assert_eq!(to_bytes([200.0, 100.0, 50.0], 0.5), [100, 50, 25]);
}

#[test]
fn a_border_edge_moves_one_step_toward_its_target() {
    let image = gradient(100, 100);
    let held = Content::whole(&image);
    let target = Content {
        left: 0,
        top: 20,
        right: 100,
        bottom: 80,
    };
    let once = held.toward(target, &image, 0.05);
    assert_eq!((once.top, once.bottom, once.left), (5, 95, 0));
    let mut now = held;
    for _ in 0..4 {
        now = now.toward(target, &image, 0.05);
    }
    assert_eq!(now, target);
    assert_eq!(target.toward(held, &image, 1.0), held);
}
