//! The schedules of the programs, in the local time of the clock.

use jiff::ZonedDateTime;
use jiff::civil::{Date, Weekday, time};

use super::model::{Day, Program, minutes};

/// One start of a schedule. Times are in seconds since 1970.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Start {
    pub(crate) program: String,
    pub(crate) at: i64,
    pub(crate) until: Option<i64>,
}

/// The schedules go back this many days: a week, and the night of the day
/// before.
const BACK: u8 = 8;

const fn day(weekday: Weekday) -> Day {
    match weekday {
        Weekday::Monday => Day::Mon,
        Weekday::Tuesday => Day::Tue,
        Weekday::Wednesday => Day::Wed,
        Weekday::Thursday => Day::Thu,
        Weekday::Friday => Day::Fri,
        Weekday::Saturday => Day::Sat,
        Weekday::Sunday => Day::Sun,
    }
}

/// `HH:MM` on `date`, in the time zone of `now`. A time that a change to
/// summer time skips moves forward, as the time zone rules say.
fn local(now: &ZonedDateTime, date: Date, minute: u16) -> Option<i64> {
    let hour = i8::try_from(minute / 60).ok()?;
    let minute = i8::try_from(minute % 60).ok()?;
    let zoned = date
        .to_datetime(time(hour, minute, 0, 0))
        .to_zoned_datetime(now.time_zone().clone())
        .ok()?;
    Some(zoned.timestamp().as_second())
}

/// The last start, at `now` or before and after `after`, of a schedule
/// whose end has not come. On the same time, the first program wins.
pub(crate) fn last(programs: &[Program], now: &ZonedDateTime, after: i64) -> Option<Start> {
    let second = now.timestamp().as_second();
    let mut found: Option<Start> = None;
    let mut date = now.date();
    for back in 0..BACK {
        if back > 0 {
            let Ok(before) = date.yesterday() else {
                break;
            };
            date = before;
        }
        for program in programs {
            for schedule in &program.schedules {
                if !schedule.days.contains(&day(date.weekday())) {
                    continue;
                }
                let Some(start) = minutes(&schedule.start) else {
                    continue;
                };
                let Some(at) = local(now, date, start) else {
                    continue;
                };
                if at > second || at <= after || found.as_ref().is_some_and(|f| f.at >= at) {
                    continue;
                }
                let until = match schedule.end.as_deref().and_then(minutes) {
                    Some(end) => {
                        let on = if end > start {
                            Some(date)
                        } else {
                            date.tomorrow().ok()
                        };
                        let Some(until) = on.and_then(|on| local(now, on, end)) else {
                            continue;
                        };
                        if until <= second {
                            continue;
                        }
                        Some(until)
                    }
                    None => None,
                };
                found = Some(Start {
                    program: program.id.clone(),
                    at,
                    until,
                });
            }
        }
    }
    found
}
