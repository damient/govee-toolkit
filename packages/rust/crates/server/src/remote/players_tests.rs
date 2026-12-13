#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use serde_json::{Value, json};
use tokio::sync::mpsc;

use super::action::Kind;
use super::guard::{Guard, Limits};
use super::run::run;
use super::tests::action;
use crate::inproc::Api;
use crate::player::tests::{call, setup};

/// `room-1` is on the default output, `room-2` on an output of its own.
async fn two_outputs(name: &str) -> (std::path::PathBuf, Api) {
    let (dir, app, _) = setup(name, 60.0);
    let rooms = json!({ "rooms": [
        { "id": "room-1", "name": "A", "devices": ["AA"] },
        { "id": "room-2", "name": "B", "devices": ["BB"], "audio": "usb:card" },
    ] });
    let (status, body) = call(&app, "PUT", "/api/rooms", &rooms.to_string()).await;
    assert!(status.is_success(), "{body}");
    let api = Api {
        app,
        client: super::REMOTE.into(),
        origin: None,
    };
    (dir, api)
}

async fn ran(api: &Api, run_kind: Kind) -> Value {
    let (out, _events) = mpsc::unbounded_channel();
    let one = super::action::Action {
        single: false,
        ..action(run_kind, 0)
    };
    run(
        api,
        &Guard::default(),
        Some(one),
        Limits {
            single: false,
            pause: 0,
        },
        &out,
    )
    .await
}

async fn state(api: &Api, query: &str) -> String {
    let player = api.get(&format!("/player?{query}")).await.unwrap();
    player["state"].as_str().unwrap_or_default().to_owned()
}

fn track(room: Option<&str>) -> Kind {
    Kind::Track {
        track: "song".to_owned(),
        repeat: false,
        room: room.map(str::to_owned),
    }
}

#[tokio::test]
async fn a_room_names_its_player_and_no_room_names_each_one() {
    let (dir, api) = two_outputs("remote-two").await;
    let done = json!({ "state": "done", "ok": true });
    assert_eq!(ran(&api, track(Some("room-1"))).await, done);
    assert_eq!(ran(&api, track(Some("room-2"))).await, done);
    assert_eq!(state(&api, "room=room-1").await, "playing");
    assert_eq!(state(&api, "room=room-2").await, "playing");

    assert_eq!(
        ran(
            &api,
            Kind::Pause {
                room: Some("room-2".to_owned())
            }
        )
        .await,
        done
    );
    assert_eq!(state(&api, "room=room-1").await, "playing");
    assert_eq!(state(&api, "room=room-2").await, "paused");

    assert_eq!(ran(&api, Kind::Pause { room: None }).await, done);
    assert_eq!(state(&api, "room=room-1").await, "paused");

    assert_eq!(
        ran(
            &api,
            Kind::Stop {
                room: Some("room-1".to_owned())
            }
        )
        .await,
        done
    );
    assert_eq!(state(&api, "room=room-1").await, "stopped");
    assert_eq!(state(&api, "room=room-2").await, "paused");

    let idle = json!({ "state": "failed", "reason": "idle" });
    assert_eq!(
        ran(
            &api,
            Kind::Pause {
                room: Some("room-1".to_owned())
            }
        )
        .await,
        idle
    );

    assert_eq!(ran(&api, Kind::Stop { room: None }).await, done);
    assert_eq!(state(&api, "room=room-2").await, "stopped");
    assert_eq!(ran(&api, Kind::Pause { room: None }).await, idle);

    // A track with no room plays on the default output.
    assert_eq!(ran(&api, track(None)).await, done);
    assert_eq!(state(&api, "").await, "playing");
    assert_eq!(state(&api, "room=room-2").await, "stopped");
    std::fs::remove_dir_all(&dir).unwrap();
}
