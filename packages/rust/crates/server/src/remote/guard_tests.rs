#![allow(clippy::unwrap_used)]

use std::time::{Duration, Instant};

use super::action::{Action, Kind};
use super::guard::{Guard, Limits, Load, Refusal};
use super::tests::action;

/// The limits of the action alone: the setting of all the actions is off.
fn load(timed: bool, playing: bool) -> Load {
    Load {
        timed,
        playing,
        ..Load::default()
    }
}

#[test]
fn one_timed_action_at_a_time_across_all_the_actions() {
    let guard = Guard::default();
    let free = |track: &str| Action {
        single: false,
        ..action(
            Kind::Track {
                track: track.to_owned(),
                repeat: false,
                room: None,
            },
            0,
        )
    };
    let rain = free("rain");
    let wind = Action {
        id: "2f3a0b3f-0000-4000-8000-000000000004".to_owned(),
        single: true,
        ..free("wind")
    };
    let all = Load {
        timed: true,
        all: Limits {
            single: true,
            pause: 0,
        },
        ..Load::default()
    };
    let now = Instant::now();
    let held = guard.admit(&rain, all, now).unwrap();
    assert_eq!(guard.admit(&wind, all, now).unwrap_err(), Refusal::Busy);
    drop(held);
    let show = Load { busy: true, ..all };
    assert_eq!(guard.admit(&wind, show, now).unwrap_err(), Refusal::Busy);
    let wind_run = guard.admit(&wind, all, now).unwrap();
    let instant = Action {
        id: "2f3a0b3f-0000-4000-8000-000000000003".to_owned(),
        ..action(
            Kind::Power {
                on: true,
                room: None,
            },
            0,
        )
    };
    let lights = Load {
        timed: false,
        ..all
    };
    assert_eq!(
        guard.admit(&instant, lights, now).unwrap_err(),
        Refusal::Busy,
        "a timed action holds the instant ones too"
    );
    drop(wind_run);
    let _on = guard.admit(&instant, lights, now).unwrap();
    assert!(
        guard.admit(&instant, lights, now).is_ok(),
        "an instant action holds nothing"
    );
}

#[test]
fn the_pause_of_all_the_actions_counts_from_any_start() {
    let guard = Guard::default();
    let one = action(Kind::Stop { room: None }, 0);
    let two = Action {
        id: "2f3a0b3f-0000-4000-8000-000000000002".to_owned(),
        ..action(
            Kind::Power {
                on: true,
                room: None,
            },
            0,
        )
    };
    let all = Load {
        all: Limits {
            single: false,
            pause: 1,
        },
        ..Load::default()
    };
    let now = Instant::now();
    drop(guard.admit(&one, all, now).unwrap());
    let later = now + Duration::from_secs(20);
    assert_eq!(
        guard.admit(&two, all, later).unwrap_err(),
        Refusal::Pause(40)
    );
    assert!(
        guard
            .admit(&two, all, now + Duration::from_secs(60))
            .is_ok()
    );
}

#[test]
fn the_limits_of_an_action_win_over_the_limits_of_all() {
    let guard = Guard::default();
    let all = Load {
        busy: true,
        all: Limits {
            single: true,
            pause: 10,
        },
        ..Load::default()
    };
    let held = action(Kind::Pause { room: None }, 0);
    assert_eq!(
        guard.admit(&held, all, Instant::now()).unwrap_err(),
        Refusal::Busy
    );
    let free = Action {
        single: false,
        ..action(Kind::Pause { room: None }, 2)
    };
    let now = Instant::now();
    drop(guard.admit(&free, all, now).unwrap());
    let later = now + Duration::from_secs(150);
    assert!(guard.admit(&free, all, later).is_ok(), "2 minutes, not 10");
    let other = Action {
        id: "2f3a0b3f-0000-4000-8000-000000000005".to_owned(),
        single: false,
        ..action(Kind::Stop { room: None }, 0)
    };
    let pause = later + Duration::from_secs(60);
    assert_eq!(
        guard.admit(&other, all, pause).unwrap_err(),
        Refusal::Pause(540),
        "a pause of 0 keeps the pause of all"
    );
}

#[test]
fn a_pause_counts_from_the_start_of_the_last_run() {
    let guard = Guard::default();
    let paused = action(Kind::Stop { room: None }, 2);
    let now = Instant::now();
    drop(guard.admit(&paused, load(false, false), now).unwrap());
    let later = now + Duration::from_secs(30);
    assert_eq!(
        guard.admit(&paused, load(false, false), later).unwrap_err(),
        Refusal::Pause(90)
    );
    assert!(
        guard
            .admit(&paused, load(false, false), now + Duration::from_secs(120))
            .is_ok()
    );
}

#[test]
fn one_run_at_a_time_holds_a_timed_action_only() {
    let guard = Guard::default();
    let timed = action(
        Kind::Track {
            track: "rain".to_owned(),
            repeat: false,
            room: None,
        },
        0,
    );
    let now = Instant::now();
    let ticket = guard.admit(&timed, load(true, false), now).unwrap();
    assert_eq!(
        guard.admit(&timed, load(true, false), now).unwrap_err(),
        Refusal::Busy
    );
    drop(ticket);
    assert_eq!(
        guard.admit(&timed, load(true, true), now).unwrap_err(),
        Refusal::Busy
    );
    assert!(guard.admit(&timed, load(true, false), now).is_ok());
    let free = Action {
        single: false,
        ..timed.clone()
    };
    let _held = guard.admit(&free, load(true, true), now).unwrap();
    let instant = action(
        Kind::Power {
            on: true,
            room: None,
        },
        0,
    );
    let _one = guard.admit(&instant, load(false, false), now).unwrap();
    assert!(guard.admit(&instant, load(false, false), now).is_ok());
}
