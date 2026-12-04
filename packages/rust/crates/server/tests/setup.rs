//! `GET /api/scan/ble`, `POST /api/provision/{endpoint}` and
//! `POST /api/ble/{endpoint}/identify`, on a simulated
//! radio.

#![cfg(feature = "ble")]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

#[path = "../../../tests/ble_wire/mod.rs"]
mod ble_wire;

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use axum::body::Body;
use axum::http::{Request, StatusCode};
use govee_toolkit::Catalog;
use govee_toolkit::ble::{Options as BleOptions, Transport};
use govee_toolkit_server::{Options, Storage, Web, router_with_ble};
use govee_toolkit_sim::ble::{BleAdapter, BleDevice, BleOptions as SimOptions};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use tower::ServiceExt;

use self::ble_wire::Radio;

/// A model of Govee's LAN list that no device file describes.
const SKU: &str = "H1141";
const ENDPOINT: &str = "11:22:33:44:55:66";
const MAC: [u8; 6] = [0xc4, 0xa2, 0xc0, 0x46, 0x64, 0x6e];

fn folder(name: &str, config: &str) -> PathBuf {
    let dir =
        std::env::temp_dir().join(format!("govee-server-setup-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let lan = "lan:\n  scan_window_ms: 20\n  cache_disabled: true\n";
    std::fs::write(dir.join("config.yaml"), format!("{lan}{config}")).unwrap();
    dir
}

fn device() -> BleDevice {
    let device = BleDevice::start(SimOptions::new(ENDPOINT, SKU));
    device.set_read_answer(0x14, &MAC);
    device.set_read_answer(0xab, &[0, 0]);
    device
}

fn ble(device: &BleDevice) -> Transport {
    let options = BleOptions {
        scan_window: Duration::from_millis(20),
        rescan_window: Duration::from_millis(20),
        connect_timeout: Duration::from_millis(200),
        status_timeout: Duration::from_millis(200),
        verify_interval: None,
        ..BleOptions::default()
    };
    let radio = Radio::new(BleAdapter::holding([device.clone()]));
    Transport::with_adapter(options, Arc::new(radio), &Catalog::embedded().unwrap()).unwrap()
}

async fn call(
    dir: &Path,
    ble: &Transport,
    method: &str,
    uri: &str,
    body: &str,
) -> (StatusCode, Value) {
    let options = Options {
        web: Web::None,
        storage: Some(Storage::in_dir(dir)),
        ..Options::default()
    };
    let request = Request::builder()
        .method(method)
        .uri(uri)
        .header("content-type", "application/json")
        .body(Body::from(body.to_owned()))
        .unwrap();
    let app = router_with_ble(&options, ble.clone()).unwrap();
    let response = app.oneshot(request).await.unwrap();
    let status = response.status();
    let body = response.into_body().collect().await.unwrap().to_bytes();
    (status, serde_json::from_slice(&body).unwrap_or(Value::Null))
}

#[tokio::test(start_paused = true)]
async fn a_listed_light_off_the_lan_is_found() {
    let dir = folder("found", "devices: {}\n");
    let device = device();
    let (status, answer) = call(&dir, &ble(&device), "GET", "/api/scan/ble", "").await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    let found = &answer["devices"][0];
    assert_eq!(found["endpoint"], json!(ENDPOINT));
    assert_eq!(found["sku"], json!(SKU));
    assert_eq!(found["family"], json!("govee-lan-listed"));
    assert!(found["category"].is_string(), "{found}");
    assert!(found["name"].is_string(), "{found}");
    assert_eq!(found["advertised"], json!(device.name()));
    // The listing declares no `power` or `color` over `ble`.
    assert_eq!(found["identify"], json!(false));
}

#[tokio::test(start_paused = true)]
async fn a_light_that_the_configuration_holds_stays_out() {
    let config = "devices:\n  \"1C:8B:C4:A2:C0:46:64:6E\":\n    name: desk\n";
    let dir = folder("configured", config);
    let (status, answer) = call(&dir, &ble(&device()), "GET", "/api/scan/ble", "").await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    assert_eq!(answer["devices"], json!([]));
}

#[tokio::test(start_paused = true)]
async fn no_saved_network_is_refused() {
    let dir = folder("missing", "devices: {}\n");
    let uri = format!("/api/provision/{ENDPOINT}");
    let (status, answer) = call(&dir, &ble(&device()), "POST", &uri, "{}").await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(answer["code"], json!("wifi_missing"));
}

#[tokio::test(start_paused = true)]
async fn a_provision_reports_each_step() {
    let dir = folder("provision", "devices: {}\n");
    let device = device();
    let ble = ble(&device);
    let uri = format!("/api/provision/{ENDPOINT}");
    let body = json!({ "network": "Home", "password": "pw", "save": true }).to_string();
    let (status, answer) = call(&dir, &ble, "POST", &uri, &body).await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    // The listing declares no join report and no LAN Control, and no light
    // answers on `lan` here.
    assert_eq!(
        answer,
        json!({ "id": null, "joined": "unknown", "lan_control": "manual", "reachable": false })
    );
    assert!(
        device
            .received()
            .iter()
            .any(|frame| frame.starts_with(&[0xa1, 0x11, 0xff])),
        "the transfer went out"
    );
    let (_, wifi) = call(&dir, &ble, "GET", "/api/wifi", "").await;
    assert_eq!(wifi, json!({ "network": "Home", "saved": true }));
}

#[tokio::test(start_paused = true)]
async fn one_light_at_a_time() {
    let dir = folder("busy", "devices: {}\n");
    let options = Options {
        web: Web::None,
        storage: Some(Storage::in_dir(&dir)),
        ..Options::default()
    };
    let app = router_with_ble(&options, ble(&device())).unwrap();
    let post = || {
        Request::post(format!("/api/provision/{ENDPOINT}"))
            .header("content-type", "application/json")
            .body(Body::from(r#"{"network":"Home"}"#))
            .unwrap()
    };
    let first = tokio::spawn(app.clone().oneshot(post()));
    tokio::time::sleep(Duration::from_millis(1)).await;
    let second = app.oneshot(post()).await.unwrap();
    assert_eq!(second.status(), StatusCode::CONFLICT);
    let body = second.into_body().collect().await.unwrap().to_bytes();
    let body: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(body["code"], json!("busy"));
    assert_eq!(first.await.unwrap().unwrap().status(), StatusCode::OK);
}

#[tokio::test(start_paused = true)]
async fn an_identify_lights_a_light_that_only_ble_reaches() {
    let dir = folder("identify", "devices: {}\n");
    // A model whose device file declares `power` and `color` over `ble`, in
    // plaintext frames.
    let device = BleDevice::start(SimOptions::new(ENDPOINT, "H61A0"));
    let ble = ble(&device);
    call(&dir, &ble, "GET", "/api/scan/ble", "").await;
    let uri = format!("/api/ble/{ENDPOINT}/identify");
    let (status, answer) = call(&dir, &ble, "POST", &uri, "").await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    assert!(
        device
            .received()
            .iter()
            .any(|frame| frame.first() == Some(&0x33)),
        "a command went out"
    );
}
