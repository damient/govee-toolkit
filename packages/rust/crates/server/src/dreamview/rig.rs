//! The lights of `DreamView` over `lan`, behind [`Rig`] for the tests.

use std::fmt;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use govee_toolkit::codec::{ArgRole, Device, FrameRate, Role};
use govee_toolkit::stream::{Rate, Resolution, SegmentStream, StreamOptions, reach};
use govee_toolkit::{Config, DeviceId, DeviceStatus, Govee, Verb};
use serde::Serialize;

use super::commands::Commands;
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
    /// The device file gives the light no segment channel and no `color`
    /// command over `lan`.
    NoColor,
}

/// One entry of `Status.lights`.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub(crate) struct Light {
    pub(crate) device: String,
    pub(crate) name: String,
    pub(crate) state: LightState,
    /// The rate of the open stream.
    pub(crate) rate_hz: Option<f64>,
    /// The zones that the stream sends, and that the mapping and the effects
    /// paint: see [`streamed`].
    pub(crate) zones: Option<usize>,
    /// Why the light did not open, for the "More details" of Studio.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) error: Option<String>,
}

/// The lowest rate that `DreamView` accepts when a measured row gives a choice.
const MIN_HZ: f64 = 10.0;

/// The zones that the stream sends: the largest measured row that keeps
/// [`MIN_HZ`], else the smallest row. Without a row, `logical`. A lamp that
/// shows 132 zones at 3 Hz shows 33 at 20 Hz.
pub(crate) fn stream_zones(rows: &[FrameRate], logical: usize) -> usize {
    let fits = rows
        .iter()
        .filter_map(|row| {
            usize::try_from(row.zones)
                .ok()
                .map(|zones| (zones, row.clean_hz))
        })
        .filter(|&(zones, _)| zones <= logical);
    let fitting: Vec<(usize, f64)> = fits.collect();
    if fitting.is_empty() {
        return logical;
    }
    fitting
        .iter()
        .filter(|&&(_, hz)| hz >= MIN_HZ)
        .map(|&(zones, _)| zones)
        .max()
        .or_else(|| fitting.iter().map(|&(zones, _)| zones).min())
        .unwrap_or(logical)
}

/// The mean of each run of `colors` that falls in one of `out` zones.
pub(crate) fn resample(colors: &[[u8; 3]], out: usize) -> Vec<[u8; 3]> {
    let len = colors.len();
    if out == 0 || len == out {
        return colors.to_vec();
    }
    (0..out)
        .map(|zone| {
            let start = zone * len / out;
            let end = ((zone + 1) * len / out).max(start + 1).min(len);
            let run = colors.get(start..end).unwrap_or(&[]);
            let mut sum = [0u32; 3];
            for color in run {
                for (total, channel) in sum.iter_mut().zip(color) {
                    *total += u32::from(*channel);
                }
            }
            let count = u32::try_from(run.len().max(1)).unwrap_or(1);
            sum.map(|total| u8::try_from(total / count).unwrap_or(u8::MAX))
        })
        .collect()
}

/// Every call returns at once or awaits the network. A light that fails
/// stops no other light.
pub(crate) trait Rig: Send + Sync + fmt::Debug {
    /// The lights of `chosen`, in its order. An empty `chosen` gives every
    /// light that takes colors over `lan`: [`LightState::Ok`].
    fn lights<'a>(&'a self, chosen: &'a [String]) -> Boxed<'a, Result<Vec<Light>, String>>;
    /// Reads the state of the light, powers it on and opens its stream at
    /// `hz`, or at the rate that its device file measured where that is
    /// lower.
    fn open<'a>(&'a self, light: &'a Light, hz: f64) -> Boxed<'a, Result<Box<dyn Sink>, String>>;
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
        let Some(painted) = reach(file, MODE) else {
            return commands(file).then_some(1);
        };
        let count = file.capabilities.segment_count();
        let logical = count
            .and_then(|c| usize::try_from(c).ok())
            .unwrap_or(painted.zones);
        Some(streamed(Some(file), logical))
    });
    let state = if !config.modes_for(id).contains(&MODE) {
        LightState::NoLan
    } else if zones.is_none() {
        LightState::NoColor
    } else {
        LightState::Ok
    };
    Light {
        device: id.to_string(),
        name,
        state,
        rate_hz: None,
        zones,
        error: None,
    }
}

/// True when the light takes its colors as `color` commands: the device file
/// gives no segment channel over `lan`, and a `color` command.
fn commands(file: &Device) -> bool {
    reach(file, MODE).is_none() && file.entry_for(MODE, Role::Color).is_some()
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

/// The `gradient` default of the segment channel in the device file.
pub(crate) fn gradient(file: &Device) -> bool {
    file.entry_for(MODE, Role::SegmentColor)
        .and_then(|(_, command)| command.args.get(command.arg_for(ArgRole::Gradient)?))
        .and_then(govee_toolkit::codec::ArgSpec::default_value)
        == Some(1)
}

/// The zones that `DreamView` streams: `reactive_zones` of the device file
/// where it gives one, else [`stream_zones`].
pub(crate) fn live_zones(file: Option<&Device>, logical: usize) -> usize {
    let Some(file) = file else {
        return logical;
    };
    let measurements = &file.measurements;
    match measurements.reactive_zones() {
        Some(zones) => usize::try_from(zones).map_or(logical, |zones| zones.min(logical)),
        None => stream_zones(measurements.frame_rate.rows(MODE), logical),
    }
}

/// True when the device file lays the zones out on a grid of cells
/// (`segment_grid`), as a lamp of stacked rings. `DreamView` gives such a
/// light one zone: no screen area or effect maps to a ring.
fn grid(file: &Device) -> bool {
    file.measurements.extra.contains_key("segment_grid")
}

/// The zones that `DreamView` streams. A [`grid`] light gets one zone. Else
/// [`live_zones`], and a unit that renders this count as a smaller one
/// refuses the stream, so the smaller count wins.
pub(crate) fn streamed(file: Option<&Device>, logical: usize) -> usize {
    if file.is_some_and(grid) {
        return logical.min(1);
    }
    let zones = live_zones(file, logical);
    let shown = file.and_then(|file| file.measurements.renders_as(u32::try_from(zones).ok()?));
    shown.map_or(zones, |shown| usize::try_from(shown).unwrap_or(zones))
}

async fn open(sdk: &Sdk, light: &Light, hz: f64) -> Result<Box<dyn Sink>, String> {
    let govee = sdk.get().await.map_err(text)?;
    let id = DeviceId::new(&light.device);
    let Some(logical) = light.zones else {
        return Err("the light has no segment channel and no color command over lan".to_owned());
    };
    let file = sdk
        .config(&govee)
        .and_then(|config| config.devices.get(&DeviceId::new(&light.device)))
        .and_then(|entry| entry.sku.as_deref())
        .and_then(|sku| govee.catalog().device(sku).ok())
        .cloned();
    let measurements = file
        .as_ref()
        .map(|file| file.measurements.clone())
        .unwrap_or_default();
    let zones = u16::try_from(streamed(file.as_ref(), logical)).map_err(|e| e.to_string())?;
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
    if file.as_ref().is_some_and(commands) {
        let rest = restore(&status);
        return Ok(Box::new(Commands::open(govee, id, &status, rest, hz)));
    }
    let rate = measurements
        .clean_hz(MODE, u32::from(zones))
        .map_or(hz, |clean| clean.min(hz));
    let options = StreamOptions {
        resolution: Resolution::Exact(zones),
        rate: Rate::Fixed(rate),
        gradient: file.as_ref().is_some_and(gradient),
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

    fn open<'a>(&'a self, light: &'a Light, hz: f64) -> Boxed<'a, Result<Box<dyn Sink>, String>> {
        Box::pin(open(&self.sdk, light, hz))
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
        let colors = resample(colors, self.channel.zones());
        self.channel.set_all(&colors).map_err(|e| e.to_string())?;
        self.channel.error().map_or(Ok(()), |e| Err(e.to_string()))
    }

    fn close(self: Box<Self>) -> Boxed<'static, ()> {
        let Self {
            channel,
            govee,
            device,
            restore,
            ..
        } = *self;
        Box::pin(async move {
            let _ = channel.close().await;
            if !restore.is_empty() {
                let _ = change::send(&govee, vec![device], restore, None).await;
            }
        })
    }
}
