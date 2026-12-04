//! The MAC, the join report and LAN Control, against a simulated device.
//!
//! Runs on the fake radio of [`ble_sim`], so it needs no Bluetooth.

#![cfg(feature = "ble")]
#![allow(clippy::expect_used)]

mod ble_wire;

use std::sync::Arc;
use std::time::Duration;

use govee_toolkit::ble::{Options, Transport};
use govee_toolkit::{
    Catalog, Config, DeviceId, Govee, Joined, LanControl, Provisioned, WifiCredentials,
};
use govee_toolkit_sim::ble::{BleAdapter, BleDevice, BleOptions};

use self::ble_wire::Radio;

const DEVICE_FILE: &str = include_str!("fixtures/ble-join.yaml");
const SKU: &str = "HTEST6";
const MAC: &str = "AA:BB:CC:DD:EE:FF";
const ENDPOINT: &str = "11:22:33:44:55:66";

const API_TYPE: u8 = 0xab;
const WIFI_MAC: u8 = 0x14;
const JOINED: u8 = 0x70;
const LAN_CONTROL_STATE: u8 = 0x71;

/// The same device, with a join report that it sends unasked.
const REPORTING: &str = "HTEST7";

fn reporting_file() -> String {
    DEVICE_FILE
        .replace(SKU, REPORTING)
        .replace("      frame: \"AA 70 <pad:20> <xor>\"\n", "")
        .replace("AA 70 ${status}", "EE 11 ${status}")
}

fn catalog() -> Catalog {
    let mut catalog = Catalog::embedded().expect("catalog");
    let reporting = reporting_file();
    catalog
        .overlay([
            ("ble-join.yaml", DEVICE_FILE),
            ("ble-report.yaml", reporting.as_str()),
        ])
        .expect("the fixtures parse");
    catalog
}

fn options() -> Options {
    Options {
        scan_window: Duration::from_millis(20),
        rescan_window: Duration::from_millis(20),
        connect_timeout: Duration::from_millis(200),
        status_timeout: Duration::from_millis(200),
        verify_interval: None,
        ..Options::default()
    }
}

async fn rig(device: &BleDevice) -> Govee {
    rig_for(device, SKU).await
}

async fn rig_for(device: &BleDevice, sku: &str) -> Govee {
    let adapter = BleAdapter::holding([device.clone()]);
    let ble = Transport::with_adapter(options(), Arc::new(Radio::new(adapter)), &catalog())
        .expect("the budget holds");
    let yaml = format!("defaults:\n  modes: [ble]\ndevices:\n  \"{MAC}\":\n    sku: \"{sku}\"\n");
    let config: Config = serde_norway::from_str(&yaml).expect("the configuration parses");
    let govee = Govee::attach(config, catalog(), [Arc::new(ble.clone()) as Arc<_>])
        .expect("the configuration applies");
    govee.scan(None).await.expect("the scan runs");
    ble.bind(&DeviceId::new(MAC), ENDPOINT)
        .expect("the scan heard it");
    govee
}

fn device() -> BleDevice {
    device_of(SKU)
}

fn device_of(sku: &str) -> BleDevice {
    let device = BleDevice::start(BleOptions::new(ENDPOINT, sku));
    device.set_read_answer(API_TYPE, &[0, 0]);
    device.set_read_answer(WIFI_MAC, &[0xc0, 0x46, 0x64, 0x6e, 0x01, 0x02]);
    device
}

fn credentials() -> WifiCredentials {
    WifiCredentials {
        network: "Net".to_owned(),
        password: "pw".to_owned(),
        utc_offset_hours: 1,
        utc_offset_minutes: 0,
    }
}

#[tokio::test(start_paused = true)]
async fn the_mac_is_the_six_bytes_of_the_reply() {
    let device = device();
    let govee = rig(&device).await;
    let mac = govee
        .device(MAC, None)
        .expect("configured")
        .wifi_mac()
        .await
        .expect("the device answers");
    assert_eq!(mac, [0xc0, 0x46, 0x64, 0x6e, 0x01, 0x02]);
}

#[tokio::test(start_paused = true)]
async fn a_join_report_and_lan_control_follow_the_transfer() {
    let device = device();
    device.set_read_answer(JOINED, &[0]);
    device.set_read_answer(LAN_CONTROL_STATE, &[1]);
    let govee = rig(&device).await;
    let handle = govee.device(MAC, None).expect("configured");

    let setup = handle.join_wifi(&credentials()).await.expect("it joins");

    assert_eq!(setup.provisioned, Provisioned::Accepted);
    assert_eq!(setup.joined, Joined::Yes);
    assert_eq!(setup.lan_control, LanControl::On);
    let sent = device.received();
    assert!(
        sent.iter()
            .any(|frame| frame.starts_with(&[0x33, 0x70, 0x01])),
        "LAN Control goes out on, got {sent:?}"
    );
    assert!(handle.lan_control_on().await.expect("it answers"));
}

#[tokio::test(start_paused = true)]
async fn a_status_other_than_zero_says_the_device_did_not_join() {
    let device = device();
    device.set_read_answer(JOINED, &[2]);
    let govee = rig(&device).await;
    let setup = govee
        .device(MAC, None)
        .expect("configured")
        .join_wifi(&credentials())
        .await
        .expect("the setup runs");
    assert_eq!(setup.joined, Joined::No);
}

/// The fixture answers no `AA 70`, so the wait runs out.
#[tokio::test(start_paused = true)]
async fn no_join_report_leaves_the_join_unknown() {
    let device = device();
    let govee = rig(&device).await;
    let setup = govee
        .device(MAC, None)
        .expect("configured")
        .join_wifi(&credentials())
        .await
        .expect("the setup runs");
    assert_eq!(setup.joined, Joined::Unknown);
    assert_eq!(setup.lan_control, LanControl::On);
}

#[tokio::test(start_paused = true)]
async fn a_join_report_sent_unasked_is_heard() {
    let device = device_of(REPORTING);
    let govee = rig_for(&device, REPORTING).await;
    let reporter = device.clone();
    tokio::spawn(async move {
        // Past the wake, the transfer and the release.
        tokio::time::sleep(Duration::from_secs(20)).await;
        reporter.report(&[0xee, 0x11, 0x00]);
    });
    let setup = govee
        .device(MAC, None)
        .expect("configured")
        .join_wifi(&credentials())
        .await
        .expect("the setup runs");
    assert_eq!(setup.joined, Joined::Yes);
    let sent = device.received();
    assert!(
        !sent.iter().any(|frame| frame.starts_with(&[0xee, 0x11])),
        "the SDK sends nothing for the report, got {sent:?}"
    );
}

/// `docs/protocol/ble.md` 4: a transfer goes out at 300 ms a frame, whether
/// the entry reads an acknowledgement or not.
#[tokio::test(start_paused = true)]
async fn the_transfer_keeps_its_pace_when_it_reads_an_answer() {
    let device = device();
    let govee = rig(&device).await;
    let start = tokio::time::Instant::now();
    govee
        .device(MAC, None)
        .expect("configured")
        .provision_wifi(&credentials())
        .await
        .expect("the device acknowledges the transfer");
    let frames = device
        .received()
        .iter()
        .filter(|frame| frame.starts_with(&[0xa1, 0x11]))
        .count();
    let gaps = u32::try_from(frames - 1).expect("a few frames");
    // The wake delay, then one gap between two frames of the transfer.
    assert!(
        start.elapsed() >= Duration::from_secs(3) + Duration::from_millis(300) * gaps,
        "{frames} frames in {:?}",
        start.elapsed()
    );
}
