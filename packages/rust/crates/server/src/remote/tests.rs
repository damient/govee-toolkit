#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use std::sync::Arc;
use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use serde_json::{Value, json};
use tokio::net::TcpListener;
use tokio::sync::mpsc;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::protocol::CloseFrame;
use tokio_tungstenite::tungstenite::protocol::frame::coding::CloseCode;

use super::action::{self, Action, Kind, Settings};
use super::guard::{Guard, Limits};
use super::run::run;
use super::{Remote, Status};
use crate::events::Events;
use crate::inproc::{Api, changes, segment};
use crate::{Options, Web, server};

const ID: &str = "7d1c3a52-0f4e-4b8e-9a51-1f6f0c2d9e10";

pub(super) fn action(run: Kind, pause: u32) -> Action {
    Action {
        id: ID.to_owned(),
        run,
        single: true,
        pause,
    }
}

fn api() -> Api {
    let options = Options {
        web: Web::None,
        ..Options::default()
    };
    Api {
        app: crate::router(&options).unwrap(),
        client: super::REMOTE.into(),
        origin: None,
    }
}

#[test]
fn an_action_has_a_kind_and_its_limits() {
    let read: Action = serde_json::from_value(json!({
        "id": ID,
        "run": { "kind": "stage_scene", "track": "rain", "scene": "storm" },
    }))
    .unwrap();
    assert!(read.single, "one run at a time is the default");
    assert_eq!(read.pause, 0);
    let written = serde_json::to_value(action(Kind::Stop { room: None }, 5)).unwrap();
    assert_eq!(written["run"], json!({ "kind": "stop" }));
    let room = |run: Kind| serde_json::to_value(action(run, 0)).unwrap()["run"].clone();
    assert_eq!(
        room(Kind::Pause {
            room: Some("hall".to_owned())
        }),
        json!({ "kind": "pause", "room": "hall" })
    );
    let bad = |run: Kind, pause: u32| action(run, pause).check().is_err();
    assert!(bad(
        Kind::Stop {
            room: Some("../x".to_owned())
        },
        0
    ));
    assert!(bad(
        Kind::Brightness {
            level: 0,
            room: None
        },
        0
    ));
    assert!(bad(
        Kind::Brightness {
            level: 101,
            room: None
        },
        0
    ));
    assert!(bad(
        Kind::Power {
            on: true,
            room: Some("../x".to_owned())
        },
        0
    ));
    assert!(!bad(
        Kind::Power {
            on: true,
            room: Some("room-1".to_owned())
        },
        0
    ));
    assert!(bad(
        Kind::Track {
            track: "../x".to_owned(),
            repeat: false,
            room: None
        },
        0
    ));
    assert!(bad(Kind::Stop { room: None }, 1441));
    assert!(!bad(
        Kind::Power {
            on: true,
            room: None
        },
        1440
    ));
    let wrong = Action {
        id: "42".to_owned(),
        ..action(Kind::Stop { room: None }, 0)
    };
    assert!(action::check_list(&[wrong]).is_err());
    assert!(
        action::check_list(&[
            action(Kind::Stop { room: None }, 0),
            action(Kind::Stop { room: None }, 0)
        ])
        .is_err()
    );
}

#[test]
fn the_identifier_the_key_and_the_relay_have_a_shape() {
    assert!(action::is_studio_id("st_abcdefghijklmnop2345"));
    assert!(!action::is_studio_id("st_short"));
    assert!(!action::is_studio_id("sk_abcdefghijklmnop2345"));
    assert!(action::is_key(&format!("sk_{}", "a1".repeat(32))));
    assert!(!action::is_key(&format!("sk_{}", "A1".repeat(32))));
    assert!(action::is_relay("wss://lv.gvetk.com/v1/studio"));
    assert!(action::is_relay("ws://127.0.0.1:9000/v1/studio"));
    assert!(!action::is_relay("ws://lv.gvetk.com/v1/studio"));
    assert!(!action::is_relay("https://lv.gvetk.com"));
}

#[test]
fn a_light_of_a_basic_scene_gets_the_change_of_studio() {
    let scene = json!({ "lights": [
        { "device": "A", "on": true, "brightness": 40, "kelvin": 3000, "color": "#ff0000" },
        { "device": "B", "on": true, "drawing": ["#ff0000"], "color": "#00ff00" },
        { "device": "C", "on": false, "brightness": 10 },
        { "device": "D" },
    ] });
    let changes = changes(&scene);
    assert_eq!(changes.len(), 3, "a light with no `on` gets nothing");
    assert_eq!(
        changes[0].1,
        json!({ "power": true, "brightness": 40, "color_temp": 3000 })
    );
    assert_eq!(changes[1].1, json!({ "power": true, "draw": ["#ff0000"] }));
    assert_eq!(changes[2].1, json!({ "power": false }));
    assert_eq!(segment("AA:BB/1 x"), "AA:BB%2F1%20x");
    let looks = json!({ "lights": [
        { "device": "E", "on": true, "scene": "2867", "hue": 120, "color": "#ff0000" },
        { "device": "F", "on": true, "music": { "effect": 3 } },
        { "device": "G", "on": true, "zones": { "colors": ["#ff0000"], "gradient": true } },
    ] });
    let looks = crate::inproc::changes(&looks);
    assert_eq!(
        looks[0].1,
        json!({ "power": true, "scene": "2867", "hue": 120 })
    );
    assert_eq!(
        looks[1].1,
        json!({ "power": true, "music": { "effect": 3 } })
    );
    assert_eq!(
        looks[2].1,
        json!({ "power": true, "segment": { "colors": ["#ff0000"] }, "gradient": true })
    );
}

async fn ran(api: &Api, guard: &Guard, found: Option<Action>) -> (Vec<Value>, Value) {
    let (out, mut events) = mpsc::unbounded_channel();
    let end = run(api, guard, found, Limits::default(), &out).await;
    drop(out);
    let mut seen = Vec::new();
    while let Some(event) = events.recv().await {
        seen.push(event);
    }
    (seen, end)
}

#[tokio::test]
async fn a_run_answers_a_reason_and_no_detail() {
    let (api, guard) = (api(), Guard::default());
    let (_, end) = ran(&api, &guard, None).await;
    assert_eq!(end, json!({ "state": "refused", "reason": "unknown" }));
    let stop = action(Kind::Stop { room: None }, 1);
    let (events, end) = ran(&api, &guard, Some(stop.clone())).await;
    assert_eq!(events, vec![json!({ "state": "started" })]);
    assert_eq!(end, json!({ "state": "done", "ok": true }));
    let (_, end) = ran(&api, &guard, Some(stop)).await;
    assert_eq!(end["reason"], "cooldown");
    assert_eq!(end["retry_after"], 60);
    let gone = action(
        Kind::BasicScene {
            scene: "scene-9".to_owned(),
        },
        0,
    );
    let (_, end) = ran(&api, &guard, Some(gone)).await;
    assert_eq!(end, json!({ "state": "failed", "reason": "missing" }));
    let (events, end) = ran(&api, &guard, Some(action(Kind::Pause { room: None }, 1))).await;
    assert_eq!(events, Vec::<Value>::new());
    assert_eq!(end, json!({ "state": "failed", "reason": "idle" }));
    let gone = Kind::Stop {
        room: Some("room-9".to_owned()),
    };
    let (_, end) = ran(&api, &guard, Some(action(gone, 0))).await;
    assert_eq!(end, json!({ "state": "failed", "reason": "missing" }));
}

/// A relay of one connection: it closes with `close`, or runs `ID` once and
/// keeps the link open.
async fn relay(close: Option<u16>) -> (String, mpsc::UnboundedReceiver<Value>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!(
        "ws://127.0.0.1:{}/v1/studio",
        listener.local_addr().unwrap().port()
    );
    let (seen, received) = mpsc::unbounded_channel();
    tokio::spawn(async move {
        let (tcp, _) = listener.accept().await.unwrap();
        let mut ws = tokio_tungstenite::accept_async(tcp).await.unwrap();
        let hello = ws.next().await.unwrap().unwrap();
        seen.send(serde_json::from_str(hello.to_text().unwrap()).unwrap())
            .ok();
        if let Some(code) = close {
            let frame = CloseFrame {
                code: CloseCode::from(code),
                reason: "".into(),
            };
            ws.send(Message::Close(Some(frame))).await.ok();
            return;
        }
        ws.send(Message::text(json!({ "type": "welcome" }).to_string()))
            .await
            .unwrap();
        let run = json!({ "type": "run", "id": "r1", "action": ID });
        ws.send(Message::text(run.to_string())).await.unwrap();
        while let Some(Ok(message)) = ws.next().await {
            let Ok(text) = message.to_text() else {
                continue;
            };
            seen.send(serde_json::from_str(text).unwrap()).ok();
        }
    });
    (url, received)
}

fn linked(url: String) -> Arc<Remote> {
    let store = Arc::new(server::Store::default());
    store
        .update(|server| {
            server.settings.remote = Settings {
                enabled: true,
                studio_id: Some("st_abcdefghijklmnop2345".to_owned()),
                key: Some(format!("sk_{}", "a1".repeat(32))),
                relay: Some(url),
                actions: vec![action(Kind::Stop { room: None }, 0)],
                ..Settings::default()
            };
        })
        .unwrap();
    let remote = Arc::new(Remote::new(store, Events::new(), true));
    remote.set_app(api().app);
    remote.restart();
    remote
}

async fn wait_for(remote: &Remote, want: &Status) {
    for _ in 0..200 {
        if remote.status() == *want {
            return;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    assert_eq!(remote.status(), *want);
}

#[tokio::test]
async fn the_link_says_hello_and_runs_what_the_relay_sends() {
    let (url, mut seen) = relay(None).await;
    let remote = linked(url);
    let hello = seen.recv().await.unwrap();
    assert_eq!(hello["type"], "hello");
    assert_eq!(hello["studio_id"], "st_abcdefghijklmnop2345");
    let started = seen.recv().await.unwrap();
    assert_eq!(
        started,
        json!({ "type": "event", "id": "r1", "data": { "state": "started" } })
    );
    let end = seen.recv().await.unwrap();
    assert_eq!(
        end,
        json!({ "type": "end", "id": "r1", "data": { "state": "done", "ok": true } })
    );
    wait_for(&remote, &Status::Online).await;
    for _ in 0..200 {
        if remote.settings().verified {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    assert!(
        remote.settings().verified,
        "a welcome marks the access as verified"
    );
}

#[tokio::test]
async fn a_refused_key_closes_the_link_until_the_settings_change() {
    let (url, _seen) = relay(Some(4001)).await;
    let remote = linked(url);
    wait_for(&remote, &Status::Refused).await;
    let (url, _seen) = relay(Some(4002)).await;
    let remote = linked(url);
    wait_for(&remote, &Status::Replaced).await;
}
