#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use std::net::SocketAddr;
use std::time::Duration;

use axum::Router;
use futures_util::{SinkExt, StreamExt};
use serde_json::Value;
use tokio::net::TcpStream;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream};

use super::stub::Stub;
use super::tests::{count, setup, start};
use crate::player::tests::call;

type Socket = WebSocketStream<MaybeTlsStream<TcpStream>>;

async fn serve(app: &Router) -> SocketAddr {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let service = app
        .clone()
        .into_make_service_with_connect_info::<SocketAddr>();
    tokio::spawn(async move { axum::serve(listener, service).await });
    address
}

async fn ask(socket: &mut Socket) -> Value {
    let message = tokio::time::timeout(Duration::from_secs(2), socket.next())
        .await
        .unwrap()
        .unwrap()
        .unwrap();
    serde_json::from_str(message.to_text().unwrap()).unwrap()
}

/// A frame of one color, in the layout of `browser.rs`.
fn frame(width: u16, height: u16, rgb: [u8; 3]) -> Message {
    let mut bytes = Vec::new();
    bytes.extend(width.to_le_bytes());
    bytes.extend(height.to_le_bytes());
    for _ in 0..usize::from(width) * usize::from(height) {
        bytes.extend(rgb);
    }
    Message::Binary(bytes.into())
}

async fn use_browser(app: &Router) {
    let (_, mut settings) = call(app, "GET", "/api/dreamview/settings", "").await;
    settings["screen"]["display"] = "browser".into();
    call(app, "PUT", "/api/dreamview/settings", &settings.to_string()).await;
}

#[tokio::test]
async fn the_screen_of_a_browser_feeds_the_run_and_its_end_stops_the_frames() {
    let (dir, app, log) = setup("browser", Stub::default());
    use_browser(&app).await;
    let refused = start(&app, "screen").await;
    assert_eq!(refused["state"], "failed", "{refused}");
    assert_eq!(refused["fault"]["code"], "no_device");

    let address = serve(&app).await;
    let url = format!("ws://{address}/api/dreamview/screen");
    let (mut browser, _) = tokio_tungstenite::connect_async(url).await.unwrap();
    assert_eq!(ask(&mut browser).await["width"], Value::Null);

    let on = start(&app, "screen").await;
    assert_eq!(on["state"], "on", "{on}");
    let wanted = ask(&mut browser).await;
    assert_eq!(wanted["width"], 160, "{wanted}");
    browser.send(frame(160, 90, [255, 0, 0])).await.unwrap();

    // The preview shows the frame that the run reads.
    let url = format!("ws://{address}/api/dreamview/preview");
    let (mut preview, _) = tokio_tungstenite::connect_async(url).await.unwrap();
    preview
        .send(Message::Text(r#"{"watch":["screen"]}"#.into()))
        .await
        .unwrap();
    let mut shown = Value::Null;
    while shown.is_null() {
        browser.send(frame(160, 90, [255, 0, 0])).await.unwrap();
        shown = ask(&mut preview).await["screen"].clone();
    }
    assert_eq!(shown["width"], 160, "{shown}");
    // `/wAA` is the base64 of the red pixel FF 00 00.
    assert!(
        shown["rgb"].as_str().unwrap().starts_with("/wAA"),
        "{shown}"
    );
    // The run sends at 10 Hz: the preview can show the first frame before the
    // second leaves.
    let sent = tokio::time::timeout(Duration::from_secs(2), async {
        while count(&log, "frame AA 4") < 2 {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    });
    assert!(sent.await.is_ok(), "{:?}", log.lock().unwrap());

    call(&app, "POST", "/api/dreamview/stop", "").await;
    assert_eq!(ask(&mut browser).await["width"], Value::Null);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[tokio::test]
async fn a_frame_that_breaks_the_layout_closes_the_link() {
    let (dir, app, _) = setup("browser-bad", Stub::default());
    let address = serve(&app).await;
    let url = format!("ws://{address}/api/dreamview/screen");
    let (mut browser, _) = tokio_tungstenite::connect_async(url).await.unwrap();
    ask(&mut browser).await;
    browser
        .send(Message::Binary(vec![2, 0, 2, 0, 1].into()))
        .await
        .unwrap();
    let closed = tokio::time::timeout(Duration::from_secs(2), browser.next())
        .await
        .unwrap();
    let code = match &closed {
        Some(Ok(Message::Close(Some(close)))) => Some(u16::from(close.code)),
        _ => None,
    };
    assert_eq!(code, Some(1008), "{closed:?}");
    std::fs::remove_dir_all(&dir).unwrap();
}
