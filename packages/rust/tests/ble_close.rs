//! What a `ble` transport does with a connection that it gives up. A device
//! takes one connection at a time, so one left open keeps the device from
//! every other controller.

#![cfg(feature = "ble")]
#![allow(clippy::expect_used, clippy::indexing_slicing)]

mod ble_fake;
mod ble_wire;

use std::sync::Arc;
use std::time::Duration;

use govee_toolkit::ble::{Options, Transport};
use govee_toolkit::codec::{Args, Encoded, Mode, encode};
use govee_toolkit::transport::{DeviceId, Verify};
use govee_toolkit_sim::ble::{BleAdapter, BleDevice, BleOptions};

use self::ble_fake::{ENDPOINT, SKU, catalog};
use self::ble_wire::Radio;

async fn connected() -> (Transport, BleDevice, DeviceId, Encoded) {
    let device = BleDevice::start(BleOptions::new(ENDPOINT, SKU));
    let transport = Transport::with_adapter(
        Options {
            scan_window: Duration::from_millis(20),
            write_drain: Duration::ZERO,
            verify_interval: None,
            ..Options::default()
        },
        Arc::new(Radio::new(BleAdapter::holding([device.clone()]))),
        &catalog(),
    )
    .expect("the budget holds");
    transport
        .scan(transport.scan_window())
        .await
        .expect("the scan runs");

    let id = DeviceId::new(ENDPOINT);
    let catalog = catalog();
    let file = catalog.device(SKU).expect("the SKU is in the catalog");
    let power = encode(file, Mode::Ble, "power", &Args::new().int("on", 1)).expect("it encodes");
    transport
        .send(&id, &power, Verify::None)
        .await
        .expect("the command goes out");
    assert!(device.is_connected());
    (transport, device, id, power)
}

#[tokio::test]
async fn a_close_disconnects_the_device() {
    let (transport, device, _, _) = connected().await;
    transport.close().await.expect("it releases");
    assert!(!device.is_connected());
}

/// The platform still reports the connection, so without the disconnection
/// the next command would write into the same one.
#[tokio::test]
async fn a_failed_write_disconnects_the_device_and_the_next_command_reconnects() {
    let (transport, device, id, power) = connected().await;

    let mut frame = vec![0; 20];
    frame[19] = 1;
    let refused = Encoded {
        frames: vec![frame],
        ..power.clone()
    };
    transport
        .send(&id, &refused, Verify::None)
        .await
        .expect_err("the check byte is wrong");
    assert!(!device.is_connected());

    transport
        .send(&id, &power, Verify::None)
        .await
        .expect("the next command opens a new link");
    assert!(device.is_connected());
}
