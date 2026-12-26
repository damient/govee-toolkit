//! `GET /api/events`, read in process.

#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use axum::Router;
use axum::body::Body;
use axum::http::{Request, StatusCode};
use govee_toolkit_server::{Options, Web, router};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use tower::ServiceExt;

async fn put_rooms(app: &Router, body: &str) -> StatusCode {
    let request = Request::put("/api/rooms")
        .header("content-type", "application/json")
        .header("x-studio-client", "tab-1")
        .body(Body::from(body.to_owned()))
        .unwrap();
    app.clone().oneshot(request).await.unwrap().status()
}

/// The stream, after the comment that opens it before any event.
async fn open_events(app: &Router) -> Body {
    let stream = app
        .clone()
        .oneshot(Request::get("/api/events").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(stream.status(), StatusCode::OK);
    assert_eq!(stream.headers()["content-type"], "text/event-stream");
    let mut body = stream.into_body();
    let first = body.frame().await.unwrap().unwrap().into_data().unwrap();
    assert!(first.starts_with(b":"), "{first:?}");
    body
}

async fn next_event(body: &mut Body) -> Value {
    let frame = body.frame().await.unwrap().unwrap();
    let text = String::from_utf8(frame.into_data().unwrap().to_vec()).unwrap();
    let data = text
        .lines()
        .find_map(|line| line.strip_prefix("data: "))
        .unwrap();
    serde_json::from_str(data).unwrap()
}

#[tokio::test]
async fn a_write_that_changes_the_state_reaches_every_reader() {
    let app = router(&Options {
        web: Web::None,
        storage: None,
        ..Options::default()
    })
    .unwrap();
    let mut body = open_events(&app).await;

    assert_eq!(put_rooms(&app, "{").await, StatusCode::BAD_REQUEST);
    assert_eq!(put_rooms(&app, r#"{"rooms":[]}"#).await, StatusCode::OK);
    let room = r#"{"rooms":[{"name":"Desk"}]}"#;
    assert_eq!(put_rooms(&app, room).await, StatusCode::OK);
    // The refused write and the write that changed nothing sent nothing.
    assert_eq!(
        next_event(&mut body).await,
        json!({ "v": 1, "kind": "changed", "what": "rooms", "client": "tab-1" })
    );
}

#[tokio::test]
async fn a_change_of_the_player_reaches_every_reader() {
    let app = router(&Options {
        web: Web::None,
        storage: None,
        ..Options::default()
    })
    .unwrap();
    let mut body = open_events(&app).await;
    let request = Request::put("/api/player/output")
        .header("content-type", "application/json")
        .body(Body::from(r#"{"lights":false}"#))
        .unwrap();
    assert_eq!(app.oneshot(request).await.unwrap().status(), StatusCode::OK);
    let event = next_event(&mut body).await;
    assert_eq!(event["kind"], "player");
    assert_eq!(event["state"], "empty");
    assert_eq!(event["output"], json!({ "lights": false, "audio": true }));
}
