//! A light with no segment channel over `lan`: one color, sent as a `color`
//! command at [`COMMAND_HZ`] at most.

use std::future::Future;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use govee_toolkit::{DeviceId, DeviceStatus, Govee, Verb};
use tokio::sync::watch;
use tokio::task::JoinHandle;

use super::rig::{Boxed, Sink, resample};
use crate::change;
use crate::devices::MODE;

/// The rate of a light that takes `color` commands. No device file measures
/// a sustained rate for this command: 2 Hz is a choice, not a measurement.
pub(crate) const COMMAND_HZ: f64 = 2.0;

/// Nothing acknowledges a command: a color that holds is sent again after
/// this wait, so a lost command does not stay on the light.
const REFRESH: Duration = Duration::from_secs(10);

/// Sends the latest color of `latest` with `period` at least between two
/// sends. An equal color is sent again after [`REFRESH`] only. The first
/// send waits one `period`: the power and brightness of the open go just
/// before it. Ends when the sender drops or when `send` fails.
pub(crate) async fn pump<F, Fut>(
    mut latest: watch::Receiver<[u8; 3]>,
    period: Duration,
    mut send: F,
) where
    F: FnMut([u8; 3]) -> Fut,
    Fut: Future<Output = Result<(), String>>,
{
    let mut last: Option<[u8; 3]> = None;
    tokio::time::sleep(period).await;
    loop {
        let rgb = *latest.borrow_and_update();
        if last != Some(rgb) {
            if send(rgb).await.is_err() {
                return;
            }
            last = Some(rgb);
            tokio::time::sleep(period).await;
            continue;
        }
        match tokio::time::timeout(REFRESH, latest.changed()).await {
            Ok(Ok(())) => {}
            Ok(Err(_)) => return,
            Err(_) => last = None,
        }
    }
}

/// The verbs that put the light back: its color or its white temperature,
/// then its brightness and its power.
fn restore(status: &DeviceStatus, mut rest: Vec<Verb>) -> Vec<Verb> {
    let shade = match (status.color_temp_kelvin, status.color) {
        (Some(kelvin), _) if kelvin > 0 => Some(Verb::ColorTemp(kelvin)),
        (_, Some(rgb)) => Some(Verb::Color(rgb)),
        _ => None,
    };
    rest.splice(0..0, shade);
    rest
}

#[derive(Debug)]
pub(crate) struct Commands {
    latest: watch::Sender<[u8; 3]>,
    error: Arc<Mutex<Option<String>>>,
    task: JoinHandle<()>,
    rate: f64,
    govee: Arc<Govee>,
    device: DeviceId,
    restore: Vec<Verb>,
}

impl Commands {
    /// Starts the sends at `hz`, or at [`COMMAND_HZ`] where that is lower.
    /// `rest` holds the brightness and the power to put back at the close.
    pub(crate) fn open(
        govee: Arc<Govee>,
        device: DeviceId,
        status: &DeviceStatus,
        rest: Vec<Verb>,
        hz: f64,
    ) -> Self {
        let rate = hz.min(COMMAND_HZ);
        let (latest, receiver) = watch::channel(status.color.unwrap_or([0; 3]));
        let error = Arc::new(Mutex::new(None));
        let task = {
            let (govee, device, error) = (Arc::clone(&govee), device.clone(), Arc::clone(&error));
            tokio::spawn(async move {
                let period = Duration::from_secs_f64(1.0 / rate);
                pump(receiver, period, |rgb| {
                    let (govee, device, error) = (&govee, &device, &error);
                    async move {
                        let sent = match govee.device(device, Some(MODE)) {
                            Ok(handle) => handle.color(rgb).await.map(|_| ()),
                            Err(e) => Err(e),
                        };
                        sent.map_err(|e| {
                            let text = e.to_string();
                            *error.lock().unwrap_or_else(PoisonError::into_inner) =
                                Some(text.clone());
                            text
                        })
                    }
                })
                .await;
            })
        };
        Self {
            latest,
            error,
            task,
            rate,
            govee,
            device,
            restore: restore(status, rest),
        }
    }
}

impl Sink for Commands {
    fn zones(&self) -> usize {
        1
    }

    fn rate_hz(&self) -> f64 {
        self.rate
    }

    fn send(&self, colors: &[[u8; 3]]) -> Result<(), String> {
        if let Some(error) = self
            .error
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
        {
            return Err(error);
        }
        if let Some(rgb) = resample(colors, 1).first() {
            self.latest.send_replace(*rgb);
        }
        Ok(())
    }

    fn close(self: Box<Self>) -> Boxed<'static, ()> {
        let Self {
            latest,
            task,
            govee,
            device,
            restore,
            ..
        } = *self;
        drop(latest);
        Box::pin(async move {
            // A send in flight ends first, so the restore does not follow it
            // back to back.
            let _ = task.await;
            if !restore.is_empty() {
                let _ = change::send(&govee, vec![device], restore, None).await;
            }
        })
    }
}
