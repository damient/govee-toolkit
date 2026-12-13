#![allow(clippy::unwrap_used, clippy::expect_used)]

use govee_toolkit::codec::{Catalog, FrameRate};

use super::rig::{gradient, live_zones, resample, stream_zones, streamed};

fn catalog() -> Catalog {
    Catalog::embedded().expect("the embedded catalog parses")
}

#[test]
fn the_stream_keeps_the_largest_measured_row_at_10_hz() {
    let row = |zones, clean_hz| FrameRate {
        zones,
        clean_hz,
        ..FrameRate::default()
    };
    let rows = [row(12, 25.0), row(33, 20.0), row(44, 8.0), row(132, 3.0)];
    assert_eq!(stream_zones(&rows, 132), 33);
    assert_eq!(stream_zones(&[row(44, 8.0), row(132, 3.0)], 132), 44);
    assert_eq!(stream_zones(&[], 15), 15);
    assert_eq!(stream_zones(&[row(20, 40.0)], 15), 15);
}

#[test]
fn a_resample_averages_each_run() {
    let colors = [[0, 0, 0], [200, 100, 0], [10, 10, 10], [30, 30, 30]];
    assert_eq!(resample(&colors, 2), vec![[100, 50, 0], [20, 20, 20]]);
    assert_eq!(resample(&colors, 4), colors.to_vec());
}

#[test]
fn reactive_zones_win_over_the_measured_rows() {
    let catalog = catalog();
    assert_eq!(live_zones(catalog.device("H6022").ok(), 132), 12);
    assert_eq!(live_zones(catalog.device("H6047").ok(), 10), 10);
    assert_eq!(live_zones(None, 15), 15);
}

#[test]
fn the_status_gives_the_zones_that_the_stream_sends() {
    let catalog = catalog();
    let rope = catalog.device("H61A0").ok();
    assert_eq!(streamed(rope, 15), 14);
    assert_eq!(streamed(rope, streamed(rope, 15)), 14);
    // A grid of rings takes one zone. A line keeps its zones.
    assert_eq!(streamed(catalog.device("H6022").ok(), 132), 1);
    assert_eq!(streamed(catalog.device("H61F2").ok(), 15), 15);
    assert_eq!(streamed(None, 15), 15);
}

#[test]
fn the_gradient_comes_from_the_device_file() {
    let catalog = catalog();
    assert!(gradient(catalog.device("H61A0").unwrap()));
    assert!(gradient(catalog.device("H619A").unwrap()));
    assert!(!gradient(catalog.device("H6047").unwrap()));
    assert!(!gradient(catalog.device("H6022").unwrap()));
}
