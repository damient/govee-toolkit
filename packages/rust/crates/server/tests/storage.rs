//! `studio.json`, `/api/settings` and the share switch.

#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use std::net::{Ipv4Addr, TcpListener};
use std::path::{Path, PathBuf};

use axum::body::Body;
use axum::http::{Request, StatusCode};
use govee_toolkit_server::{Options, Storage, Web, router, serve};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tower::ServiceExt;

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("govee-server-test-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn options(dir: &Path) -> Options {
    Options {
        web: Web::None,
        storage: Some(Storage::in_dir(dir)),
        ..Options::default()
    }
}

async fn call(options: &Options, request: Request<Body>) -> (StatusCode, Value) {
    let response = router(options).unwrap().oneshot(request).await.unwrap();
    let status = response.status();
    let body = response.into_body().collect().await.unwrap().to_bytes();
    (status, serde_json::from_slice(&body).unwrap())
}

fn get(uri: &str) -> Request<Body> {
    Request::get(uri).body(Body::empty()).unwrap()
}

fn send(method: &str, uri: &str, body: &str) -> Request<Body> {
    Request::builder()
        .method(method)
        .uri(uri)
        .header("content-type", "application/json")
        .body(Body::from(body.to_owned()))
        .unwrap()
}

#[tokio::test]
async fn settings_start_at_the_defaults_and_survive_a_restart() {
    let dir = folder("settings");
    let (status, settings) = call(&options(&dir), get("/api/settings")).await;
    assert_eq!(status, StatusCode::OK);
    let server = json!({
        "version": env!("CARGO_PKG_VERSION"),
        "sdk": govee_toolkit::VERSION,
        "desktop": null,
        "os": std::env::consts::OS,
        "local": true,
        "https": option_env!("GOVEE_HTTPS_PORT").and_then(|port| port.parse::<u16>().ok()),
        "updates": option_env!("GOVEE_NO_UPDATE_CHECK").is_none_or(|value| value.is_empty() || value == "0" || value == "false"),
    });
    let work = json!(dir.join("Govee Studio"));
    assert_eq!(
        settings,
        json!({ "theme": "dark", "language": null, "advanced": false, "favorites": [], "work_folder": work, "transition_ms": 0, "server": server })
    );

    let change = json!({ "theme": "light", "language": "en" }).to_string();
    let (status, settings) = call(&options(&dir), send("PUT", "/api/settings", &change)).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        settings,
        json!({ "theme": "light", "language": "en", "advanced": false, "favorites": [], "work_folder": work, "transition_ms": 0, "server": server })
    );

    // A new router reads the file again, as a restart does.
    let (_, settings) = call(&options(&dir), get("/api/settings")).await;
    assert_eq!(settings["theme"], "light");
    let file: Value =
        serde_json::from_str(&std::fs::read_to_string(dir.join("studio.json")).unwrap()).unwrap();
    assert_eq!(file.get("server"), None);
    assert_eq!(file["studio"]["version"], "0.1.0");
    assert_eq!(file["studio"]["settings"]["language"], "en");
    std::fs::remove_dir_all(&dir).unwrap();

    let change = json!({ "transition_ms": 1500 }).to_string();
    let (status, settings) = call(&options(&dir), send("PUT", "/api/settings", &change)).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(settings["transition_ms"], 1500);
    let (_, settings) = call(&options(&dir), get("/api/settings")).await;
    assert_eq!(settings["transition_ms"], 1500);
    let over = json!({ "transition_ms": 3100 }).to_string();
    let (status, _) = call(&options(&dir), send("PUT", "/api/settings", &over)).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn a_pref_that_is_not_valid_changes_nothing() {
    let dir = folder("settings-invalid");
    for body in [
        r#"{"theme":"pink"}"#,
        r#"{"colour":1}"#,
        r#"{"server":{"version":"9"}}"#,
        "[]",
        r#"{"language":"../x"}"#,
    ] {
        let (status, answer) = call(&options(&dir), send("PUT", "/api/settings", body)).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
        assert!(answer["error"].is_string());
    }
    assert!(!dir.join("studio.json").exists());
    std::fs::remove_dir_all(&dir).unwrap();
}

#[tokio::test]
async fn a_server_with_no_storage_keeps_settings_in_memory_and_has_no_backup() {
    let options = Options {
        web: Web::None,
        storage: None,
        ..Options::default()
    };
    let (status, _) = call(&options, get("/api/settings")).await;
    assert_eq!(status, StatusCode::OK);
    let (status, _) = call(&options, get("/api/backup")).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

async fn raw(addr: std::net::SocketAddr, request: &str) -> Value {
    let mut stream = tokio::net::TcpStream::connect(addr).await.unwrap();
    stream.write_all(request.as_bytes()).await.unwrap();
    let mut response = String::new();
    stream.read_to_string(&mut response).await.unwrap();
    serde_json::from_str(response.split("\r\n\r\n").nth(1).unwrap()).unwrap()
}

fn start(dir: &Path) -> std::net::SocketAddr {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let addr = listener.local_addr().unwrap();
    let options = options(dir);
    tokio::spawn(async move { serve(listener, &options).await });
    addr
}

#[tokio::test]
async fn the_share_switch_survives_a_restart() {
    let dir = folder("share");
    let addr = start(&dir);
    let body = r#"{"shared":true}"#;
    let request = format!(
        "POST /api/share HTTP/1.1\r\nHost: {addr}\r\nContent-Type: application/json\r\n\
         Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    let state = raw(addr, &request).await;
    if state["error"] == "no network address" {
        // A host with no network: nothing to share, nothing to keep.
        return;
    }
    assert_eq!(state["shared"], true, "{state}");
    let file = std::fs::read_to_string(dir.join("server.json")).unwrap();
    assert!(file.contains("\"share\": true"), "{file}");

    let second = start(&dir);
    let request = format!("GET /api/share HTTP/1.1\r\nHost: {second}\r\nConnection: close\r\n\r\n");
    assert_eq!(raw(second, &request).await["shared"], true);
    std::fs::remove_dir_all(&dir).unwrap();
}
