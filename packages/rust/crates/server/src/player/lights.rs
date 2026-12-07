//! What the player sends to the lights of the room, behind [`Lights`] so
//! that the session is tested without hardware. `lan.rs` is the output.

use std::collections::BTreeMap;
use std::fmt;

use govee_toolkit::DeviceId;
use govee_toolkit::stream::Rate;

use super::engine::Fault;
use crate::devices::MODE;
use crate::facts;
use crate::stage::fx::Kind;
use crate::stage::{Output, RoomPixels, Scene, Zones};

/// The rate of a stream when the scene gives none, in hertz.
const RATE_HZ: f64 = 30.0;

/// The lowest rate that a stream keeps when the scene gives no `zones`, in
/// hertz. At 3 Hz (132 zones of a lamp) the lights lag the music.
const FLOOR_HZ: f64 = 20.0;

/// The zones of a light when the scene gives none: every pixel, unless the
/// device file measured a clean rate under [`FLOOR_HZ`] there. Then the
/// largest measured count that keeps [`FLOOR_HZ`].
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

/// The brightness of a light when the scene gives none, in percent. The
/// brightness of the light before the scene comes back at the stop: a
/// brightness kept from another scene can be 0, which renders a stream
/// almost black.
const BRIGHTNESS: u8 = 100;

/// The shortest gap between two colors that a bulb receives, in seconds.
pub(crate) const BULB_GAP: f64 = 0.45;

/// How the player drives one light of the room.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct LightPlan {
    pub(crate) device: DeviceId,
    /// `false` for a bulb, which takes a color in place of a stream.
    pub(crate) stream: bool,
    /// The pixels that the engine renders for the light.
    pub(crate) pixels: usize,
    /// The zones of the stream.
    pub(crate) zones: usize,
    pub(crate) rate: Rate,
    pub(crate) gradient: bool,
    /// 1 to 100.
    pub(crate) brightness: u8,
    /// The zone count of the `segment` entry on [`MODE`], for the preview of
    /// a `cues` scene. `None` when the device file is not known or has none.
    pub(crate) segments: Option<usize>,
}

/// The plan of each light that has pixels, in room order. The rate of the
/// scene is capped by the clean rate of the device file for that zone
/// count. Where the device file measured none, the SDK picks its fallback.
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

/// The output of the lights. Every call returns at once: the work that
/// waits on the network runs in the background, and a light that fails
/// shows in [`Lights::faults`] while the others go ahead.
pub(crate) trait Lights: Send + fmt::Debug {
    /// Powers each light, sets its brightness, opens the streams and
    /// paints black.
    fn open(&mut self);
    /// Sends the frame at `t`, in seconds of the music. `beat` is the index
    /// of a beat that comes within `bulbs.lead` of the scene, if any.
    fn frame(&mut self, t: f64, output: &Output, beat: Option<u32>);
    /// Paints black, holds it, closes the streams, and puts each bulb back.
    fn stop(&mut self);
    fn faults(&mut self) -> Vec<Fault>;
}

/// When a bulb takes a color: ahead of each beat, at most one each
/// [`BULB_GAP`]. With no beat in the music, and after its last beat, each
/// [`BULB_GAP`].
#[derive(Debug, Clone, Default)]
pub(crate) struct Pacer {
    last: Option<f64>,
    beat: Option<u32>,
}

impl Pacer {
    /// `last_beat` is the time of the last beat of the music, in seconds.
    pub(crate) fn due(&mut self, t: f64, beat: Option<u32>, last_beat: Option<f64>) -> bool {
        if self.last.is_some_and(|last| (t - last).abs() < BULB_GAP) {
            return false;
        }
        let due = if last_beat.is_some_and(|last| t <= last) {
            beat.is_some() && beat != self.beat
        } else {
            true
        };
        if due {
            self.last = Some(t);
            self.beat = beat.or(self.beat);
        }
        due
    }
}

/// The colors of `zones` zones from the pixels of a light: each zone is the
/// mean of its pixels.
pub(crate) fn resample(rgb: &[u8], zones: usize) -> Vec<[u8; 3]> {
    let pixels = rgb.as_chunks::<3>().0;
    if pixels.len() == zones || pixels.is_empty() {
        let mut out = Vec::with_capacity(zones);
        out.extend_from_slice(pixels);
        out.resize(zones, [0, 0, 0]);
        return out;
    }
    (0..zones)
        .map(|zone| {
            let from = zone * pixels.len() / zones;
            let to = ((zone + 1) * pixels.len() / zones).max(from + 1);
            let group = pixels.get(from..to).unwrap_or_default();
            let mut sum = [0_u32; 3];
            for p in group {
                for (s, c) in sum.iter_mut().zip(p) {
                    *s += u32::from(*c);
                }
            }
            let n = u32::try_from(group.len()).unwrap_or(1).max(1);
            sum.map(|s| u8::try_from(s / n).unwrap_or(u8::MAX))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bulb_takes_one_color_per_beat_and_never_two_within_the_gap() {
        let mut pacer = Pacer::default();
        assert!(pacer.due(1.0, Some(3), Some(9.0)));
        assert!(!pacer.due(1.05, Some(3), Some(9.0)));
        assert!(!pacer.due(1.2, Some(4), Some(9.0)));
        assert!(pacer.due(1.5, Some(4), Some(9.0)));
        assert!(!pacer.due(2.0, None, Some(9.0)));
        let mut free = Pacer::default();
        assert!(free.due(0.0, None, None));
        assert!(!free.due(0.3, None, None));
        assert!(free.due(0.5, None, None));
    }

    #[test]
    fn a_bulb_takes_a_color_each_gap_after_the_last_beat() {
        let mut pacer = Pacer::default();
        assert!(pacer.due(8.7, Some(9), Some(9.0)));
        assert!(!pacer.due(9.0, None, Some(9.0)));
        assert!(!pacer.due(9.1, None, Some(9.0)));
        assert!(pacer.due(9.2, None, Some(9.0)));
        assert!(!pacer.due(9.5, None, Some(9.0)));
        assert!(pacer.due(9.7, None, Some(9.0)));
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
