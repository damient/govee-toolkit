#![allow(clippy::unwrap_used)]

use jiff::ZonedDateTime;
use jiff::civil::date;
use jiff::tz::TimeZone;
use serde_json::json;

use super::model::Program;
use super::schedule::last;

fn program(id: &str, schedules: &serde_json::Value) -> Program {
    serde_json::from_value(json!({
        "id": id, "name": id, "room": "room-1", "base": "base", "schedules": schedules,
    }))
    .unwrap()
}

fn paris(year: i16, month: i8, day: i8, hour: i8, minute: i8) -> ZonedDateTime {
    date(year, month, day)
        .at(hour, minute, 0, 0)
        .to_zoned_datetime(TimeZone::get("Europe/Paris").unwrap())
        .unwrap()
}

fn second(zoned: &ZonedDateTime) -> i64 {
    zoned.timestamp().as_second()
}

#[test]
fn a_schedule_starts_on_its_days_until_its_end() {
    // 2026-12-10 is a Thursday.
    let programs = [program(
        "p",
        &json!([{ "days": ["thu"], "start": "18:00", "end": "23:00" }]),
    )];
    let start = last(&programs, &paris(2026, 12, 10, 19, 30), 0).unwrap();
    assert_eq!(start.at, second(&paris(2026, 12, 10, 18, 0)));
    assert_eq!(start.until, Some(second(&paris(2026, 12, 10, 23, 0))));
    assert!(last(&programs, &paris(2026, 12, 10, 23, 0), 0).is_none());
    assert!(last(&programs, &paris(2026, 12, 10, 17, 59), 0).is_none());
    assert!(last(&programs, &paris(2026, 12, 11, 19, 0), 0).is_none());
}

#[test]
fn an_end_before_the_start_is_on_the_next_day() {
    let programs = [program(
        "p",
        &json!([{ "days": ["thu"], "start": "22:00", "end": "06:00" }]),
    )];
    let start = last(&programs, &paris(2026, 12, 11, 2, 0), 0).unwrap();
    assert_eq!(start.until, Some(second(&paris(2026, 12, 11, 6, 0))));
}

#[test]
fn a_start_before_the_last_decision_does_not_count() {
    let programs = [program(
        "p",
        &json!([{ "days": ["thu"], "start": "18:00" }]),
    )];
    let now = paris(2026, 12, 10, 19, 0);
    let since = second(&paris(2026, 12, 10, 18, 30));
    assert!(last(&programs, &now, since).is_none());
    // With no end, the last start of the week counts.
    let start = last(&programs, &paris(2026, 12, 15, 9, 0), 0).unwrap();
    assert_eq!(start.at, second(&paris(2026, 12, 10, 18, 0)));
}

#[test]
fn of_two_schedules_the_later_start_wins() {
    let programs = [
        program(
            "a",
            &json!([{ "days": ["thu"], "start": "18:00", "end": "23:00" }]),
        ),
        program(
            "b",
            &json!([{ "days": ["thu"], "start": "20:00", "end": "21:00" }]),
        ),
    ];
    let start = last(&programs, &paris(2026, 12, 10, 20, 30), 0).unwrap();
    assert_eq!(start.program, "b");
}

#[test]
fn a_time_that_summer_time_skips_moves_forward() {
    // On 2026-03-29, the clocks of Paris go from 02:00 to 03:00.
    let programs = [program(
        "p",
        &json!([{ "days": ["sun"], "start": "02:30" }]),
    )];
    let start = last(&programs, &paris(2026, 3, 29, 3, 45), 0).unwrap();
    assert_eq!(start.at, second(&paris(2026, 3, 29, 3, 30)));
}
