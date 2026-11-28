//! `GET /api/events`: the changes that the server takes, as server-sent
//! events, so that every open Studio shows them. Each event is one JSON
//! object with `v` and `kind`.

use std::convert::Infallible;
use std::sync::Arc;

use axum::extract::{Request, State};
use axum::http::{HeaderMap, Method};
use axum::middleware::Next;
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::response::{IntoResponse, Response};
use futures_util::stream;
use serde_json::{Value, json};
use tokio::sync::broadcast;
use tokio::sync::broadcast::error::RecvError;

/// The events that a slow reader can fall behind by. Past that, it gets
/// `changed` over `all` and reads the state again.
const CAPACITY: usize = 64;

/// The value of `v`. Increase it on a change that an older Studio cannot read.
const VERSION: u8 = 1;

/// The request header that names the Studio tab that sends a request. The
/// event of the request carries it back as `client`.
pub(crate) const CLIENT: &str = "x-studio-client";

/// The request header that asks `GET /api/devices/{id}/status` to send what
/// it read to every reader. Studio sets it on a read that the user asks for:
/// a read just after power on can still answer `on: false`.
pub(crate) const SHARE: &str = "x-studio-share";

#[derive(Debug, Clone)]
pub(crate) struct Events(broadcast::Sender<Arc<str>>);

impl Events {
    pub(crate) fn new() -> Self {
        Self(broadcast::channel(CAPACITY).0)
    }

    /// `client` comes from the headers of the request. With no reader, the
    /// event goes nowhere.
    pub(crate) fn publish(&self, kind: &str, event: Value, headers: &HeaderMap) {
        let client = headers.get(CLIENT).and_then(|value| value.to_str().ok());
        self.0.send(encode(kind, event, client)).ok();
    }
}

fn encode(kind: &str, mut event: Value, client: Option<&str>) -> Arc<str> {
    if let Some(fields) = event.as_object_mut() {
        fields.insert("v".to_owned(), json!(VERSION));
        fields.insert("kind".to_owned(), json!(kind));
        fields.insert("client".to_owned(), json!(client));
    }
    Arc::from(event.to_string())
}

fn lagged() -> Arc<str> {
    encode("changed", json!({ "what": "all" }), None)
}

pub(crate) async fn stream(State(events): State<Events>) -> Response {
    let events = stream::unfold(events.0.subscribe(), |mut receiver| async move {
        let data = match receiver.recv().await {
            Ok(data) => data,
            Err(RecvError::Lagged(_)) => lagged(),
            Err(RecvError::Closed) => return None,
        };
        Some((Ok::<_, Infallible>(Event::default().data(&*data)), receiver))
    });
    Sse::new(events)
        .keep_alive(KeepAlive::default())
        .into_response()
}

/// What a successful write changed, by its path inside `/api`. `/apply`
/// publishes its own event.
fn area(method: &Method, path: &str) -> Option<&'static str> {
    if method == Method::GET || method == Method::HEAD {
        return None;
    }
    match path {
        "/devices" => Some("devices"),
        "/rooms" => Some("rooms"),
        "/presets" => Some("presets"),
        "/backup" | "/backup/restore" | "/reset" => Some("all"),
        _ if path.starts_with("/presets/") => Some("presets"),
        _ => None,
    }
}

/// Publish `changed` after a write that succeeded.
pub(crate) async fn watch(State(events): State<Events>, request: Request, next: Next) -> Response {
    let Some(what) = area(request.method(), request.uri().path()) else {
        return next.run(request).await;
    };
    let headers = request.headers().clone();
    let response = next.run(request).await;
    if response.status().is_success() {
        events.publish("changed", json!({ "what": what }), &headers);
    }
    response
}
