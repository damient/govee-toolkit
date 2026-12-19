//! What the player sends to the lights, behind [`Lights`] for the tests.

use std::collections::BTreeMap;
use std::fmt;
use std::ops::Range;
use std::sync::Arc;
use std::time::Duration;

use govee_toolkit::DeviceId;
use govee_toolkit::stream::Rate;

use super::engine::{Fault, Holds};
use super::palettes::SceneLibrary;
use crate::devices::MODE;
use crate::facts;
use crate::stage::fx::Kind;
use crate::stage::{Output, RoomPixels, Scene, Zones};

const RATE_HZ: f64 = 30.0;

/// The lowest rate of the default zone count. Under it, the lights lag.
const FLOOR_HZ: f64 = 20.0;

fn default_zones(file: Option<&govee_toolkit::codec::Device>, pixels: usize) -> usize {
    let Some(file) = file else { return pixels };
    let count = u32::try_from(pixels).unwrap_or(u32::MAX);
    if file
        .measurements
        .clean_hz(MODE, count)
        .is_none_or(|hz| hz >= FLOOR_HZ)
    {
        return pixels;
    }
    file.measurements
        .frame_rate
        .rows(MODE)
        .iter()
        .filter(|row| row.clean_hz >= FLOOR_HZ && row.zones < count)
        .map(|row| row.zones)
        .max()
        .and_then(|zones| usize::try_from(zones).ok())
        .unwrap_or(pixels)
}

/// Percent. A brightness kept from another scene can be 0: a stream at 0 is
/// almost black. The stop puts the brightness of the light back.
const BRIGHTNESS: u8 = 100;

/// The shortest gap between two colors that a bulb receives, in seconds.
pub(crate) const BULB_GAP: f64 = 0.45;

/// A bulb that keeps one color receives it again after this many seconds,
/// in case a datagram was lost.
const BULB_REFRESH: f64 = 2.0;

/// A change of a channel up to this value does not count as a new color.
const BULB_STEP: u8 = 2;

/// `true` when `to` differs from `from` by more than [`BULB_STEP`] on a
/// channel.
pub(crate) fn changed(from: Option<[u8; 3]>, to: [u8; 3]) -> bool {
    from.is_none_or(|from| from.iter().zip(to).any(|(a, b)| a.abs_diff(b) > BULB_STEP))
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct LightPlan {
    pub(crate) device: DeviceId,
    /// `false` for a bulb, which takes a color in place of a stream.
    pub(crate) stream: bool,
    pub(crate) pixels: usize,
    pub(crate) zones: usize,
    pub(crate) rate: Rate,
    pub(crate) gradient: bool,
    /// 1 to 100.
    pub(crate) brightness: u8,
    /// The zones of the `segment` entry on [`MODE`], for the `cues` preview.
    pub(crate) segments: Option<usize>,
}

/// In room order. The clean rate of the device file caps the scene rate.
/// Where the device file measured none, the SDK picks its fallback.
pub(crate) fn plans(
    scene: &Scene,
    room: &RoomPixels,
    skus: &BTreeMap<DeviceId, String>,
) -> Vec<LightPlan> {
    room.lights
        .iter()
        .map(|light| {
            let device = DeviceId::new(&light.device);
            let settings = scene.lights.get(&light.device).cloned().unwrap_or_default();
            let pixels = light.pixels.len();
            let file = skus.get(&device).and_then(|sku| facts::device(sku));
            let zones = match &settings.zones {
                Some(Zones::Count(count)) => usize::try_from(*count).unwrap_or(pixels),
                Some(Zones::Steps(steps)) => steps
                    .first()
                    .and_then(|step| usize::try_from(step.zones).ok())
                    .unwrap_or(pixels),
                None => default_zones(file, pixels),
            };
            let clean = file.and_then(|file| {
                let count = u32::try_from(zones).unwrap_or(u32::MAX);
                file.measurements.clean_hz(MODE, count)
            });
            let want = settings.rate_hz.unwrap_or(RATE_HZ);
            LightPlan {
                stream: light.kind != Kind::Bulb,
                pixels,
                zones: zones.max(1),
                rate: clean.map_or(Rate::Measured, |clean| Rate::Fixed(want.min(clean))),
                gradient: settings.gradient.unwrap_or(false),
                brightness: settings.brightness.unwrap_or(BRIGHTNESS),
                segments: file
                    .and_then(|file| govee_toolkit::Supported::of(file, MODE).segments)
                    .map(|segments| segments.zones),
                device,
            }
        })
        .collect()
}

#[derive(Debug, Clone, Default)]
pub(crate) struct Entry {
    pub(crate) blackout: bool,
    /// Without a blackout, the scene comes in from the look of each light over
    /// this time.
    pub(crate) transition: Duration,
    pub(crate) scenes: BTreeMap<String, Arc<SceneLibrary>>,
}

/// Every call returns at once, and the network work runs in the background.
/// A light that fails shows in [`Lights::faults`]. The others go ahead.
pub(crate) trait Lights: Send + fmt::Debug {
    /// Powers each light, sets the brightness, opens the streams, and paints
    /// black for a blackout.
    fn open(&mut self);
    /// `t` in seconds of music. A stream takes `now`, the frame of `t`. A
    /// bulb takes `ahead`, the frame of `t + bulbs.lead`, so that its own fade
    /// ends near `t + bulbs.lead`. `beat` is a beat index within `bulbs.lead`.
    fn frame(&mut self, t: f64, now: &Output, ahead: &Output, beat: Option<u32>);
    fn stop(&mut self);
    fn faults(&mut self) -> Vec<Fault>;
    /// A light that leaves the scene closes its stream: the tasks end when
    /// the streams are closed. A light that comes back opens again.
    fn hold(&mut self, holds: &Holds, level: u8) -> Vec<tokio::task::JoinHandle<()>> {
        let _ = (holds, level);
        Vec::new()
    }
}

/// A bulb takes a color ahead of each beat, at most once per [`BULB_GAP`].
/// After the last beat, or with no beat, it takes a color when the color
/// changes, at most once per [`BULB_GAP`], and once per [`BULB_REFRESH`]
/// when it does not. A send on a change starts at the change, not on a
/// fixed grid, so two bulbs that the same wave reaches together light
/// together.
#[derive(Debug, Clone, Default)]
pub(crate) struct Pacer {
    last: Option<f64>,
    beat: Option<u32>,
}

impl Pacer {
    /// `last_beat` is the time of the last beat of the music, in seconds.
    /// `changed`: the color differs from the last color sent.
    pub(crate) fn due(
        &mut self,
        t: f64,
        beat: Option<u32>,
        last_beat: Option<f64>,
        changed: bool,
    ) -> bool {
        let since = self.last.map(|last| (t - last).abs());
        if since.is_some_and(|since| since < BULB_GAP) {
            return false;
        }
        let due = if last_beat.is_some_and(|last| t <= last) {
            beat.is_some() && beat != self.beat
        } else {
            changed || since.is_none_or(|since| since >= BULB_REFRESH)
        };
        if due {
            self.last = Some(t);
            self.beat = beat.or(self.beat);
        }
        due
    }
}

pub(crate) fn resample(rgb: &[u8], zones: usize) -> Vec<[u8; 3]> {
    let pixels = rgb.as_chunks::<3>().0;
    if pixels.len() == zones || pixels.is_empty() {
        let mut out = Vec::with_capacity(zones);
        out.extend_from_slice(pixels);
        out.resize(zones, [0, 0, 0]);
        return out;
    }
    mean_runs(pixels, zones)
}

/// `zones` must not be 0.
pub(crate) fn zone_run(zone: usize, zones: usize, len: usize) -> Range<usize> {
    let from = zone * len / zones;
    from..((zone + 1) * len / zones).max(from + 1).min(len)
}

pub(crate) fn mean_runs(pixels: &[[u8; 3]], zones: usize) -> Vec<[u8; 3]> {
    (0..zones)
        .map(|zone| {
            let run = pixels
                .get(zone_run(zone, zones, pixels.len()))
                .unwrap_or_default();
            let mut sum = [0_u32; 3];
            for pixel in run {
                for (total, channel) in sum.iter_mut().zip(pixel) {
                    *total += u32::from(*channel);
                }
            }
            let count = u32::try_from(run.len()).unwrap_or(1).max(1);
            sum.map(|total| u8::try_from(total / count).unwrap_or(u8::MAX))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bulb_takes_one_color_per_beat_and_never_two_within_the_gap() {
        let mut pacer = Pacer::default();
        assert!(pacer.due(1.0, Some(3), Some(9.0), true));
        assert!(!pacer.due(1.05, Some(3), Some(9.0), true));
        assert!(!pacer.due(1.2, Some(4), Some(9.0), true));
        assert!(pacer.due(1.5, Some(4), Some(9.0), true));
        assert!(!pacer.due(2.0, None, Some(9.0), true));
    }

    #[test]
    fn with_no_beat_a_bulb_takes_a_color_when_it_changes() {
        let mut free = Pacer::default();
        assert!(free.due(0.0, None, None, true));
        assert!(!free.due(0.3, None, None, true));
        assert!(!free.due(0.5, None, None, false));
        assert!(!free.due(1.0, None, None, false));
        assert!(free.due(1.13, None, None, true));
        assert!(!free.due(3.0, None, None, false));
        assert!(free.due(3.2, None, None, false));
    }

    #[test]
    fn a_change_of_a_step_or_less_is_the_same_color() {
        assert!(changed(None, [0, 0, 0]));
        assert!(!changed(Some([10, 10, 10]), [12, 8, 10]));
        assert!(changed(Some([10, 10, 10]), [13, 10, 10]));
    }

    #[test]
    fn a_bulb_that_changes_takes_a_color_each_gap_after_the_last_beat() {
        let mut pacer = Pacer::default();
        assert!(pacer.due(8.7, Some(9), Some(9.0), true));
        assert!(!pacer.due(9.0, None, Some(9.0), true));
        assert!(!pacer.due(9.1, None, Some(9.0), true));
        assert!(pacer.due(9.2, None, Some(9.0), true));
        assert!(!pacer.due(9.5, None, Some(9.0), true));
        assert!(pacer.due(9.7, None, Some(9.0), true));
    }

    #[test]
    fn a_zone_is_the_mean_of_its_pixels() {
        let rgb = [0, 0, 0, 100, 100, 100, 200, 0, 0, 0, 0, 200];
        assert_eq!(resample(&rgb, 4).len(), 4);
        assert_eq!(resample(&rgb, 2), [[50, 50, 50], [100, 0, 100]]);
        assert_eq!(resample(&rgb, 1), [[75, 25, 75]]);
        assert_eq!(resample(&[9, 9, 9], 3), [[9, 9, 9], [9, 9, 9], [9, 9, 9]]);
    }

    #[test]
    fn the_default_zones_keep_the_floor_rate_that_the_device_file_measured() {
        let lamp = facts::device("H6022");
        assert!(lamp.is_some());
        assert_eq!(default_zones(lamp, 132), 33);
        assert_eq!(default_zones(lamp, 20), 20);
        assert_eq!(default_zones(facts::device("H61A0"), 42), 42);
        assert_eq!(default_zones(None, 132), 132);
    }
}
