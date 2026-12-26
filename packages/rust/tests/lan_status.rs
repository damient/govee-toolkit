//! A `lan` status read against a simulated device that loses replies. On the
//! loopback with ephemeral ports: no hardware, no multicast and no privileges.

#![cfg(feature = "lan")]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

use std::time::Duration;

use govee_toolkit::codec::{Args, Catalog, Encoded, Mode};
use govee_toolkit::lan::{Options, State, Transport};
use govee_toolkit_sim::{Faults, Simulator};

mod common;

use common::{SKU, id};

async fn start() -> (Transport, Simulator) {
    let simulator = common::simulator(SKU).await;
    let transport = Transport::start(Options {
        endpoints: common::endpoints(&simulator),
        refresh_interval: None,
        scan_window: Duration::from_millis(200),
        status_timeout: Duration::from_millis(150),
        ..Options::default()
    })
    .await
    .expect("the socket binds");
    transport
        .scan(Duration::from_millis(300))
        .await
        .expect("the scan goes out");
    (transport, simulator)
}

fn status_request() -> Encoded {
    let catalog = Catalog::embedded().expect("embedded catalog");
    let device = catalog.device(SKU).expect("the SKU is in the catalog");
    govee_toolkit::codec::encode(device, Mode::Lan, "status", &Args::new())
        .expect("the command encodes")
}

fn status_requests(simulator: &Simulator) -> usize {
    simulator
        .received()
        .iter()
        .filter(|received| received.cmd != "scan" && received.is_status_request())
        .count()
}

#[tokio::test]
async fn a_status_request_that_goes_unanswered_is_sent_again() {
    let (transport, simulator) = start().await;
    // The scan reply is the first answer: the second, to the first status
    // request, is the one that drops.
    simulator.set_faults(Faults {
        drop_one_in: Some(2),
        ..Faults::default()
    });

    transport
        .status(&id(), &status_request())
        .await
        .expect("the second request is answered");

    assert_eq!(status_requests(&simulator), 2);
    let health = transport.health(&id()).expect("the device is known");
    assert_eq!(health.state, State::Ok);
}

#[tokio::test]
async fn a_silent_device_gets_two_requests_and_one_failure() {
    let (transport, simulator) = start().await;
    simulator.set_silent(true);

    let error = transport
        .status(&id(), &status_request())
        .await
        .expect_err("a silent device answers nothing");

    assert_eq!(error.code(), "unreachable");
    assert_eq!(status_requests(&simulator), 2);
    let health = transport.health(&id()).expect("the device is known");
    assert_eq!(health.failures, 1);
}

/// A caller that joined the request of another one never sends, so no failed
/// send tells it about the close.
#[tokio::test]
async fn a_close_ends_every_status_request_and_the_breaker_does_not_count_it() {
    let (transport, simulator) = start().await;
    simulator.set_silent(true);

    let request = status_request();
    let device = id();
    let (sender, joined, ()) = tokio::join!(
        transport.status(&device, &request),
        transport.status(&device, &request),
        async {
            tokio::time::sleep(Duration::from_millis(30)).await;
            transport.close().await;
        }
    );

    assert_eq!(sender.expect_err("the close ends it").code(), "released");
    assert_eq!(joined.expect_err("the close ends it").code(), "released");
    assert_eq!(status_requests(&simulator), 1);
    let health = transport.health(&id()).expect("the device is known");
    assert_eq!(health.failures, 0);
}

#[tokio::test]
async fn a_close_ends_a_scan_and_the_next_scan_sends_its_own_request() {
    let (transport, _simulator) = start().await;
    // Past half of the next window, in which a scan shares the last replies.
    let window = Duration::from_secs(1);
    tokio::time::sleep(window * 6 / 10).await;

    let started = std::time::Instant::now();
    let (scan, ()) = tokio::join!(transport.scan(window), async {
        tokio::time::sleep(Duration::from_millis(30)).await;
        transport.close().await;
    });

    assert_eq!(scan.expect_err("the close ends it").code(), "released");
    assert!(started.elapsed() < window / 2);
    let found = transport
        .scan(Duration::from_millis(300))
        .await
        .expect("the scan goes out");
    assert_eq!(found.len(), 1);
}
