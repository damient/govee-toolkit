#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::net::{Ipv4Addr, SocketAddr};
use std::time::Duration;

use super::verify::VERIFY_DELAY;
use super::*;
use crate::codec::{Catalog, Mode};
use crate::lan::Options;
use crate::transport::error::Error;

#[test]
fn a_verification_waits_long_enough_for_every_device_file() {
    let catalog = Catalog::embedded().unwrap();
    for device in catalog.devices() {
        let measured = &device.measurements;
        let settle = measured.status_settle(Mode::Lan).unwrap_or_default();
        let gap = measured.command_gap(Mode::Lan).unwrap_or_default();
        assert!(settle <= VERIFY_DELAY, "{}: {settle:?}", device.sku);
        assert!(gap < VERIFY_DELAY, "{}: {gap:?}", device.sku);
    }
}

async fn transport(scan_target: SocketAddr) -> Transport {
    Transport::start(Options {
        endpoints: Endpoints {
            scan_target,
            reply_bind: SocketAddr::from((Ipv4Addr::LOCALHOST, 0)),
            control_port: 1,
            multicast_group: None,
        },
        refresh_interval: None,
        scan_window: Duration::from_millis(50),
        ..Options::default()
    })
    .await
    .expect("the socket binds")
}

/// Regression: a status request to a light that left the network closed the
/// socket, and the requests in flight to the other lights failed.
#[tokio::test]
async fn a_device_that_left_the_network_keeps_the_socket_open() {
    let group = tokio::net::UdpSocket::bind((Ipv4Addr::LOCALHOST, 0))
        .await
        .unwrap();
    let transport = transport(group.local_addr().unwrap()).await;
    let gone = Error::io("sending", std::io::ErrorKind::HostUnreachable.into());

    let out = transport.release_if_refused::<()>(Err(gone)).await;

    assert!(out.is_err());
    assert!(transport.shared.socket.is_open());
}

/// Regression: it failed with `io`, which the server reported as a fault.
#[tokio::test]
async fn a_send_after_a_close_is_released() {
    let target = SocketAddr::from((Ipv4Addr::LOCALHOST, 9));
    let transport = transport(target).await;

    transport.close().await;
    let sent = transport.shared.socket.send_to(b"{}", target).await;

    assert_eq!(sent.unwrap_err().code(), "released");
}
