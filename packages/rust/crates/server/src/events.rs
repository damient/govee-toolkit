//! `GET /api/events`. `docs/server.md` describes each event.

use std::convert::Infallible;
use std::sync::Arc;

use axum::extract::{Request, State};
use axum::http::HeaderMap;
use axum::middleware::Next;
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::response::{IntoResponse, Response};
use futures_util::{StreamExt, stream};
use serde_json::{Value, json};
use tokio::sync::broadcast;
use tokio::sync::broadcast::error::RecvError;

/// A reader that falls this many events behind gets `changed` over `all`.
const CAPACITY: usize = 64;

/// The value of `v`. Increase it on a change that an older Studio cannot read.
const VERSION: u8 = 1;

/// Names the Studio tab of a request. Its event carries it back as `client`.
pub(crate) const CLIENT: &str = "x-studio-client";

/// Asks the status route to publish what it read as a `status` event.
pub(crate) const SHARE: &str = "x-studio-share";

#[derive(Debug, Clone)]
pub(crate) struct Events(broadcast::Sender<Arc<str>>);

impl Events {
    pub(crate) fn new() -> Self {
        Self(broadcast::channel(CAPACITY).0)
    }

    pub(crate) fn subscribe(&self) -> broadcast::Receiver<Arc<str>> {
        self.0.subscribe()
    }

    /// With no reader, the event goes nowhere.
    pub(crate) fn publish(&self, kind: &str, event: Value, client: Option<&str>) {
        self.0.send(encode(kind, event, client)).ok();
    }
}

pub(crate) fn client(headers: &HeaderMap) -> Option<&str> {
    headers.get(CLIENT).and_then(|value| value.to_str().ok())
}

/// `basic:<id>` or `remote:<id>`: the `applied` event carries it as `origin`.
pub(crate) const ORIGIN: &str = "x-studio-origin";

/// At most 160 bytes: a longer value is dropped.
pub(crate) fn origin(headers: &HeaderMap) -> Option<&str> {
    let value = headers.get(ORIGIN)?.to_str().ok()?;
    (!value.is_empty() && value.len() <= 160).then_some(value)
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
    // A proxy can hold the head of the answer until the first byte of the body.
    let open = stream::iter([Ok(Event::default().comment("open"))]);
    Sse::new(open.chain(events))
        .keep_alive(KeepAlive::default())
        .into_response()
}

/// A response extension that [`watch`] publishes as one `changed` per area.
#[derive(Debug, Clone)]
pub(crate) struct Changed(Vec<&'static str>);

pub(crate) fn changed(mut response: Response, areas: Vec<&'static str>) -> Response {
    if !areas.is_empty() {
        response.extensions_mut().insert(Changed(areas));
    }
    response
}

pub(crate) async fn watch(State(events): State<Events>, request: Request, next: Next) -> Response {
    let client = request.headers().get(CLIENT).cloned();
    let response = next.run(request).await;
    if let Some(Changed(areas)) = response.extensions().get::<Changed>() {
        let client = client.as_ref().and_then(|value| value.to_str().ok());
        for what in areas {
            events.publish("changed", json!({ "what": what }), client);
        }
    }
    response
}
