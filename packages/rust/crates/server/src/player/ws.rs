//! `GET /api/player/ws`: the preview. A binary message per frame (see
//! [`super::engine::encode`]), a text message with the JSON state per
//! change. The commands go over HTTP: a message from the client is ignored.

use std::sync::Arc;

use axum::body::Bytes;
use axum::extract::State;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::response::Response;
use tokio::sync::broadcast::Receiver;
use tokio::sync::broadcast::error::RecvError;

use super::Player;
use super::routes::Sources;

pub(super) async fn upgrade(State(sources): State<Sources>, socket: WebSocketUpgrade) -> Response {
    let player = Arc::clone(&sources.player);
    socket.on_upgrade(move |socket| preview(socket, player))
}

/// `None` when the channel closed. A reader that lags skips what it missed.
async fn next<T: Clone>(receiver: &mut Receiver<T>) -> Option<T> {
    loop {
        match receiver.recv().await {
            Ok(value) => return Some(value),
            Err(RecvError::Lagged(_)) => {}
            Err(RecvError::Closed) => return None,
        }
    }
}

async fn preview(mut socket: WebSocket, player: Arc<Player>) {
    let mut states = player.states.subscribe();
    let mut frames = player.frames.subscribe();
    let first = Message::Text(player.state().to_string().into());
    if socket.send(first).await.is_err() {
        return;
    }
    loop {
        let message = tokio::select! {
            state = next(&mut states) => match state {
                Some(state) => Message::Text((*state).into()),
                None => break,
            },
            frame = next(&mut frames) => match frame {
                Some(frame) => Message::Binary(Bytes::copy_from_slice(&frame)),
                None => break,
            },
            received = socket.recv() => match received {
                Some(Ok(Message::Close(_)) | Err(_)) | None => break,
                Some(Ok(_)) => continue,
            },
        };
        if socket.send(message).await.is_err() {
            break;
        }
    }
}
