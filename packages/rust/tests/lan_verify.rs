//! When the verification behind a `lan` command goes out.

#![cfg(feature = "lan")]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

use std::sync::Arc;
use std::time::Duration;

use govee_toolkit::codec::{Args, Catalog, Encoded, Mode};
use govee_toolkit::lan::{Options, Transport, Verify};
use govee_toolkit_sim::Simulator;

mod common;

use common::{SKU, id, wait_for};

const GAP: Duration = Duration::from_millis(50);

struct Rig {
    transport: Transport,
    simulator: Simulator,
    power: Encoded,
    status: Arc<Encoded>,
}

impl Rig {
    async fn start() -> Self {
        let simulator = common::simulator(SKU).await;
        let transport = Transport::start(Options {
            endpoints: common::endpoints(&simulator),
            refresh_interval: None,
            ..Options::default()
        })
        .await
        .expect("the socket binds");
        transport
            .scan(Duration::from_millis(300))
            .await
            .expect("the scan goes out");
        simulator.clear();

        let catalog = Catalog::embedded().expect("embedded catalog");
        let device = catalog.device(SKU).expect("the SKU is in the catalog");
        let encode = |name, args: &Args| {
            govee_toolkit::codec::encode(device, Mode::Lan, name, args).expect("it encodes")
        };
        Self {
            power: encode("power", &Args::new().int("on", 1)),
            status: Arc::new(encode("status", &Args::new())),
            transport,
            simulator,
        }
    }

    async fn send(&self, verified: bool) {
        let verify = if verified {
            Verify::With(Arc::clone(&self.status))
        } else {
            Verify::None
        };
        self.transport
            .send(&id(), &self.power, verify)
            .await
            .expect("the command goes out");
    }

    /// Whether each datagram the device got is a status request.
    fn requests(&self) -> Vec<bool> {
        let received = self.simulator.received();
        received.iter().map(|r| r.cmd == self.status.cmd).collect()
    }
}

/// A device can drop the command that follows a command and a status request.
#[tokio::test]
async fn the_verification_goes_out_behind_the_last_command() {
    let rig = Rig::start().await;
    for _ in 0..3 {
        rig.send(true).await;
        tokio::time::sleep(GAP).await;
    }
    wait_for(|| (rig.requests().len() == 4).then_some(()))
        .await
        .expect("the verification goes out");
    assert_eq!(rig.requests(), [false, false, false, true]);
}

/// An armed device answers no status, and its silence is not a failure.
#[tokio::test]
async fn a_stream_frame_cancels_the_verification_that_waits() {
    let rig = Rig::start().await;
    rig.send(true).await;
    rig.send(false).await;
    tokio::time::sleep(Duration::from_millis(900)).await;
    assert_eq!(rig.requests(), [false, false]);
}

#[tokio::test]
async fn commands_that_never_stop_are_verified_all_the_same() {
    let rig = Rig::start().await;
    for _ in 0..30 {
        rig.send(true).await;
        tokio::time::sleep(GAP).await;
    }
    assert!(rig.requests().contains(&true));
}
