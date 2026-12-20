#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::net::{Ipv4Addr, SocketAddr};
use std::time::Duration;

use super::*;
use crate::lan::Options;
use crate::transport::error::Error;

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

/// Regression: a status request in flight during a close failed with an `io`
/// error, which the server reported as a fault.
#[tokio::test]
async fn a_send_after_a_close_is_released() {
    let target = SocketAddr::from((Ipv4Addr::LOCALHOST, 9));
    let transport = transport(target).await;

    transport.close().await;
    let sent = transport.shared.socket.send_to(b"{}", target).await;

    assert_eq!(sent.unwrap_err().code(), "released");
}
