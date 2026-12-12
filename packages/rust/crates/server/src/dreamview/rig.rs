//! The lights of `DreamView` over `lan`, behind [`Rig`] for the tests.

use std::fmt;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use govee_toolkit::stream::{Rate, Resolution, SegmentStream, StreamOptions, reach};
use govee_toolkit::{Config, DeviceId, DeviceStatus, Govee, Verb};
use serde::Serialize;

use crate::change;
use crate::devices::{MODE, Sdk};

pub(crate) type Boxed<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum LightState {
    Ok,
    Unreachable,
    /// `config.yaml` does not enable `lan` for the light.
    NoLan,
    /// The device file gives the light no segment channel over `lan`.
    NoSegments,
}

/// One entry of `Status.lights`.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub(crate) struct Light {
    pub(crate) device: String,
    pub(crate) name: String,
    pub(crate) state: LightState,
    /// The rate of the open stream.
    pub(crate) rate_hz: Option<f64>,
    /// The zone count of the stream, or of the device file before the open.
    pub(crate) zones: Option<usize>,
}

/// Every call returns at once or awaits the network. A light that fails
/// stops no other light.
pub(crate) trait Rig: Send + Sync + fmt::Debug {
    /// The lights of `chosen`, in its order. An empty `chosen` gives every
    /// light that has a segment channel over `lan`.
    fn lights<'a>(&'a self, chosen: &'a [String]) -> Boxed<'a, Result<Vec<Light>, String>>;
    /// Reads the state of the light, powers it on and opens its stream.
    fn open<'a>(&'a self, light: &'a Light) -> Boxed<'a, Result<Box<dyn Sink>, String>>;
}

/// The stream of one light.
pub(crate) trait Sink: Send + Sync + fmt::Debug {
    fn zones(&self) -> usize;
    fn rate_hz(&self) -> f64;
    /// Returns at once. An error means that the stream failed.
    fn send(&self, colors: &[[u8; 3]]) -> Result<(), String>;
    /// Closes the stream, then puts back the power and the brightness that
    /// the light had at the open. The disarm puts back its color.
    fn close(self: Box<Self>) -> Boxed<'static, ()>;
}

#[derive(Debug)]
pub(crate) struct Hardware {
    pub(crate) sdk: Arc<Sdk>,
}

fn describe(govee: &Govee, config: &Config, id: &DeviceId) -> Light {
    let name = config.name_for(id).unwrap_or_default().to_owned();
    let file = config
        .devices
        .get(id)
        .and_then(|entry| entry.sku.as_deref())
        .and_then(|sku| govee.catalog().device(sku).ok());
    let zones = file.and_then(|file| {
        let painted = reach(file, MODE)?;
        let count = file.capabilities.segment_count();
        Some(
            count
                .and_then(|c| usize::try_from(c).ok())
                .unwrap_or(painted.zones),
        )
    });
    let state = if !config.modes_for(id).contains(&MODE) {
        LightState::NoLan
    } else if zones.is_none() {
        LightState::NoSegments
    } else {
        LightState::Ok
    };
    Light {
        device: id.to_string(),
        name,
        state,
        rate_hz: None,
        zones,
    }
}

/// The verbs that put back what the stream does not: the disarm restores
/// the color, and the lamp drops a third command sent back to back.
fn restore(status: &DeviceStatus) -> Vec<Verb> {
    let mut verbs: Vec<Verb> = status
        .brightness
        .map(Verb::Brightness)
        .into_iter()
        .collect();
    if status.on == Some(false) {
        verbs.push(Verb::Power(false));
    }
    verbs
}

#[allow(clippy::needless_pass_by_value, reason = "the signature of `map_err`")]
fn text(error: govee_toolkit::Error) -> String {
    error.to_string()
}

async fn open(sdk: &Sdk, light: &Light) -> Result<Box<dyn Sink>, String> {
    let govee = sdk.get().await.map_err(text)?;
    let id = DeviceId::new(&light.device);
    let Some(zones) = light.zones.and_then(|z| u16::try_from(z).ok()) else {
        return Err("the light has no segment channel over lan".to_owned());
    };
    sdk.fades().stop(&id);
    let handle = govee.device(&id, Some(MODE)).map_err(text)?;
    // Before the arm: a lamp answers no status while its channel is armed.
    let status = handle.status().await.map_err(text)?;
    let mut verbs = Vec::new();
    if status.on != Some(true) {
        verbs.push(Verb::Power(true));
    }
    verbs.push(Verb::Brightness(100));
    let (applied, _) = change::send(&govee, vec![id.clone()], verbs, None)
        .await
        .map_err(text)?;
    if let Some((_, error)) = applied.failures().next() {
        return Err(error.to_string());
    }
    let options = StreamOptions {
        resolution: Resolution::Exact(zones),
        rate: Rate::Measured,
        gradient: false,
    };
    let stream = handle.open_stream(options).await.map_err(text)?;
    Ok(Box::new(Stream {
        channel: stream,
        govee,
        device: id,
        restore: restore(&status),
    }))
}

impl Rig for Hardware {
    fn lights<'a>(&'a self, chosen: &'a [String]) -> Boxed<'a, Result<Vec<Light>, String>> {
        Box::pin(async move {
            let govee = self.sdk.get().await.map_err(|e| e.to_string())?;
            let Some(config) = self.sdk.config(&govee) else {
                return Ok(Vec::new());
            };
            if chosen.is_empty() {
                let all = config.devices.keys().map(|id| describe(&govee, config, id));
                return Ok(all.filter(|light| light.state == LightState::Ok).collect());
            }
            Ok(chosen
                .iter()
                .map(|id| describe(&govee, config, &DeviceId::new(id)))
                .collect())
        })
    }

    fn open<'a>(&'a self, light: &'a Light) -> Boxed<'a, Result<Box<dyn Sink>, String>> {
        Box::pin(open(&self.sdk, light))
    }
}

#[derive(Debug)]
struct Stream {
    channel: SegmentStream,
    govee: Arc<Govee>,
    device: DeviceId,
    restore: Vec<Verb>,
}

impl Sink for Stream {
    fn zones(&self) -> usize {
        self.channel.zones()
    }

    fn rate_hz(&self) -> f64 {
        self.channel.rate_hz()
    }

    fn send(&self, colors: &[[u8; 3]]) -> Result<(), String> {
        self.channel.set_all(colors).map_err(|e| e.to_string())?;
        self.channel.error().map_or(Ok(()), |e| Err(e.to_string()))
    }

    fn close(self: Box<Self>) -> Boxed<'static, ()> {
        let Self {
            channel,
            govee,
            device,
            restore,
        } = *self;
        Box::pin(async move {
            let _ = channel.close().await;
            if !restore.is_empty() {
                let _ = change::send(&govee, vec![device], restore, None).await;
            }
        })
    }
}
