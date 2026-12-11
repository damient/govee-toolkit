#![allow(clippy::unwrap_used, clippy::expect_used)]

use super::*;

/// The `measurements:` block of `devices/H61A0.yaml`, verbatim.
const H61A0: &str = "
unit_length_m: 3
native_pixels: 42
segment_count_app: 10
resolution_changepoints: [1, 2, 3, 4, 5, 6, 7, 9, 11, 14, 21, 42]
arm_settle_ms: 50
latency_idle_ms:
  median: 16
  p95: 28
  max: 39
  loss: \"0/30 requests\"
ble:
  read_round_trip_ms: 63
  sustained_writes_hz: 130
  write_budget_hz: 100
  write_drain_ms: 50
  burst_frames_before_stall: 100
  burst_recovery_s: 20
  addressable_zones: 15
frame_rate:
  lan:
    - { zones: 20,  payload_bytes: 62,  clean_hz: 40, breaks_at_hz: 45 }
    - { zones: 60,  payload_bytes: 182, clean_hz: 25, breaks_at_hz: 30 }
    - { zones: 120, payload_bytes: 362, clean_hz: 20, breaks_at_hz: 25 }
";

fn measured() -> Measurements {
    serde_norway::from_str(H61A0).expect("the H61A0 measurements parse")
}

#[test]
fn what_the_sdk_does_not_read_is_carried_through_untouched() {
    let m = measured();
    assert_eq!(m.unit_length_m, Some(3.0));
    assert_eq!(m.native_pixels, Some(42));
    assert_eq!(m.frame_rate.rows(Mode::Lan).len(), 3);
    assert!(m.extra.contains_key("latency_idle_ms"));
    assert_eq!(m.arm_settle(), Duration::from_millis(50));
    assert_eq!(m.resolution_changepoints.first(), Some(&1));
    assert_eq!(m.resolution_changepoints.last(), Some(&42));
    assert!(!m.extra.contains_key("resolution_changepoints"));
}

#[test]
fn a_count_between_two_changepoints_renders_as_the_lower_one() {
    let m = measured();
    assert_eq!(m.renders_as(42), Some(42));
    assert_eq!(m.renders_as(30), Some(21));
    assert_eq!(m.renders_as(10), Some(9));
    assert_eq!(m.renders_as(120), Some(42));
}

#[test]
fn a_unit_nobody_swept_answers_no_changepoint() {
    let m: Measurements = serde_norway::from_str("unit_length_m: 5").expect("parses");
    assert_eq!(m.renders_as(10), None);
}

#[test]
fn the_settle_time_is_read_off_the_unit_that_was_measured() {
    let m: Measurements = serde_norway::from_str("arm_settle_ms: 80").expect("parses");
    assert_eq!(m.arm_settle(), Duration::from_millis(80));
    assert!(!m.extra.contains_key("arm_settle_ms"));
}

#[test]
fn a_unit_nobody_measured_waits_the_default_and_never_zero() {
    let m: Measurements = serde_norway::from_str("unit_length_m: 5").expect("parses");
    assert_eq!(m.arm_settle_ms, None);
    assert_eq!(m.arm_settle(), DEFAULT_ARM_SETTLE);
    assert!(!m.arm_settle().is_zero());
}

#[test]
fn the_disarm_settle_is_read_off_the_unit_or_waits_the_default() {
    let m: Measurements = serde_norway::from_str("disarm_settle_ms: 400").expect("parses");
    assert_eq!(m.disarm_settle(), Duration::from_millis(400));
    assert!(!m.extra.contains_key("disarm_settle_ms"));
    let m: Measurements = serde_norway::from_str("unit_length_m: 5").expect("parses");
    assert_eq!(m.disarm_settle(), DEFAULT_DISARM_SETTLE);
}

#[test]
fn a_status_settle_answers_only_for_the_mode_it_was_measured_over() {
    let m: Measurements = serde_norway::from_str("status_settle_ms: { lan: 400 }").expect("parses");
    assert_eq!(m.status_settle(Mode::Lan), Some(Duration::from_millis(400)));
    assert_eq!(m.status_settle(Mode::Ble), None);
    let unmeasured = Measurements::default();
    assert_eq!(unmeasured.status_settle(Mode::Lan), None);
}

#[test]
fn the_write_budget_is_read_off_the_unit_that_was_measured() {
    let m = measured();
    assert_eq!(m.ble.write_budget_hz, Some(100.0));
    assert_eq!(m.ble.write_drain_ms, Some(50));
    assert_eq!(m.ble.sustained_writes_hz, Some(130.0));
    assert_eq!(m.ble.burst_frames_before_stall, Some(100));
    assert!(m.ble.extra.is_empty());
}

#[test]
fn a_unit_nobody_measured_over_ble_records_no_budget() {
    let m: Measurements = serde_norway::from_str("unit_length_m: 5").expect("parses");
    assert_eq!(m.ble.write_budget_hz, None);
    assert_eq!(m.ble.write_drain_ms, None);
}

#[test]
fn a_mode_nobody_ran_the_stutter_test_on_answers_nothing() {
    // The unit's `measurements.ble` block records a write budget, which is
    // not a frame rate: no row is derived from it.
    let m = measured();
    assert!(m.frame_rate.rows(Mode::Ble).is_empty());
    assert_eq!(m.clean_hz(Mode::Ble, 15), None);
}

#[test]
fn a_zone_count_is_answered_by_the_smallest_row_that_covers_it() {
    let m = measured();
    assert_eq!(m.clean_hz(Mode::Lan, 20), Some(40.0));
    assert_eq!(m.clean_hz(Mode::Lan, 1), Some(40.0));
    assert_eq!(m.clean_hz(Mode::Lan, 21), Some(25.0));
    assert_eq!(m.clean_hz(Mode::Lan, 60), Some(25.0));
    assert_eq!(m.clean_hz(Mode::Lan, 119), Some(20.0));
}

#[test]
fn past_the_last_row_the_slowest_measured_rate_stands() {
    assert_eq!(measured().clean_hz(Mode::Lan, 255), Some(20.0));
}

#[test]
fn a_unit_nobody_measured_answers_nothing() {
    let m: Measurements = serde_norway::from_str("unit_length_m: 5").expect("parses");
    assert_eq!(m.clean_hz(Mode::Lan, 10), None);
}

#[test]
fn a_bare_table_is_the_lan_one_and_answers_for_no_other_mode() {
    let m: Measurements =
        serde_norway::from_str("frame_rate:\n  - { zones: 20, clean_hz: 40 }\n").expect("parses");
    assert_eq!(m.clean_hz(Mode::Lan, 10), Some(40.0));
    assert_eq!(m.clean_hz(Mode::Ble, 10), None);
    assert!(m.frame_rate.rows(Mode::Ble).is_empty());
}

#[test]
fn a_table_keyed_by_mode_answers_per_mode() {
    let m: Measurements = serde_norway::from_str(
        "frame_rate:\n  lan:\n    - { zones: 20, clean_hz: 40 }\n  \
             ble:\n    - { zones: 15, clean_hz: 5 }\n",
    )
    .expect("parses");
    assert_eq!(m.clean_hz(Mode::Lan, 10), Some(40.0));
    assert_eq!(m.clean_hz(Mode::Ble, 10), Some(5.0));
    assert_eq!(m.clean_hz(Mode::Cloud, 10), None);
}

#[test]
fn rows_out_of_order_answer_the_same() {
    let m: Measurements = serde_norway::from_str(
        "frame_rate:\n  - { zones: 120, clean_hz: 20 }\n  - { zones: 20, clean_hz: 40 }\n",
    )
    .expect("parses");
    assert_eq!(m.clean_hz(Mode::Lan, 20), Some(40.0));
}

#[test]
fn a_command_gap_answers_only_for_the_mode_it_was_measured_over() {
    let m: Measurements = serde_norway::from_str("command_gap_ms: { lan: 50 }").expect("parses");
    assert_eq!(m.command_gap(Mode::Lan), Some(Duration::from_millis(50)));
    assert_eq!(m.command_gap(Mode::Ble), None);
    assert!(!m.extra.contains_key("command_gap_ms"));
}
