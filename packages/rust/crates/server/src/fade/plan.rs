//! The steps of a transition. No I/O: [`super`] sends them.
//!
//! The firmware fades nothing on `lan`, so a transition sends a ramp of
//! brightness and color values. A look that a light plays on its own (a
//! scene, a music effect, a drawing, a paint of zones) has no value to ramp
//! between. From a solid color, the light ramps to the main color of the look
//! and then takes it. Else the light dims to its lowest level, takes the
//! look, and comes back up.

use std::time::Duration;

use govee_toolkit::Verb;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Tone {
    Rgb([u8; 3]),
    /// In kelvin.
    White(i64),
}

impl Tone {
    pub(crate) fn verb(self) -> Verb {
        match self {
            Self::Rgb(rgb) => Verb::Color(rgb),
            Self::White(kelvin) => Verb::ColorTemp(kelvin),
        }
    }

    /// `None` between a color and a white: the light dims through the change.
    pub(crate) fn mix(self, to: Self, f: f64) -> Option<Self> {
        match (self, to) {
            (Self::Rgb(a), Self::Rgb(b)) => Some(Self::Rgb([
                channel(a[0], b[0], f),
                channel(a[1], b[1], f),
                channel(a[2], b[2], f),
            ])),
            (Self::White(a), Self::White(b)) => Some(Self::White(level(a, b, f))),
            _ => None,
        }
    }
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "the value stays between two channels"
)]
pub(crate) fn channel(a: u8, b: u8, f: f64) -> u8 {
    (f64::from(a) + (f64::from(b) - f64::from(a)) * f).round() as u8
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    reason = "a brightness or a white stays far below 2^52"
)]
pub(crate) fn level(a: i64, b: i64, f: f64) -> i64 {
    (a as f64 + (b - a) as f64 * f).round() as i64
}

/// What the light shows when the transition starts.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Start {
    pub(crate) on: bool,
    pub(crate) brightness: i64,
    /// `None` when the light reported neither a color nor a white.
    pub(crate) tone: Option<Tone>,
    /// The light plays a look of its own: a scene, a music effect, a drawing
    /// or a paint of zones.
    pub(crate) look: bool,
}

/// A change of `POST /api/apply`, split for the plan.
#[derive(Debug, Clone, Default)]
pub(crate) struct Want {
    pub(crate) power: Option<bool>,
    pub(crate) brightness: Option<i64>,
    pub(crate) tone: Option<Tone>,
    /// Each other verb: a scene, a music effect, a paint of zones, a gradient.
    pub(crate) look: Vec<Verb>,
    pub(crate) draw: Option<Vec<[u8; 3]>>,
    /// The main color of the look, for each light: [`main`].
    pub(crate) main: Option<[u8; 3]>,
}

/// The color that most of `colors` are near, as the mean of those colors.
/// Black is left out. `None` with no color left.
pub(crate) fn main(colors: &[[u8; 3]]) -> Option<[u8; 3]> {
    let lit: Vec<[u8; 3]> = colors
        .iter()
        .copied()
        .filter(|rgb| rgb.iter().any(|c| *c >= 16))
        .collect();
    let bucket = |rgb: &[u8; 3]| rgb.map(|c| c >> 5);
    let mut best: Option<([u8; 3], usize)> = None;
    for rgb in &lit {
        let count = lit
            .iter()
            .filter(|other| bucket(other) == bucket(rgb))
            .count();
        if best.is_none_or(|(_, most)| count > most) {
            best = Some((bucket(rgb), count));
        }
    }
    let (near, count) = best?;
    let members = lit.iter().filter(|rgb| bucket(rgb) == near);
    let sums = members.fold([0_usize; 3], |[r, g, b], [dr, dg, db]| {
        [
            r + usize::from(*dr),
            g + usize::from(*dg),
            b + usize::from(*db),
        ]
    });
    Some(sums.map(|sum| u8::try_from(sum / count).unwrap_or(u8::MAX)))
}

impl Want {
    pub(crate) fn of(verbs: Vec<Verb>, draw: Option<Vec<[u8; 3]>>) -> Self {
        let mut want = Self {
            draw,
            ..Self::default()
        };
        for verb in verbs {
            match verb {
                Verb::Power(on) => want.power = Some(on),
                Verb::Brightness(level) => want.brightness = Some(level),
                Verb::Color(rgb) => want.tone = Some(Tone::Rgb(rgb)),
                Verb::ColorTemp(kelvin) => want.tone = Some(Tone::White(kelvin)),
                other => want.look.push(other),
            }
        }
        want
    }

    fn plays_a_look(&self) -> bool {
        !self.look.is_empty() || self.draw.is_some()
    }

    /// The verbs of the look and the tone, sent at once.
    fn look_verbs(&self) -> Vec<Verb> {
        let mut verbs: Vec<Verb> = self.tone.map(Tone::verb).into_iter().collect();
        verbs.extend(self.look.iter().cloned());
        verbs
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Segment {
    Send {
        verbs: Vec<Verb>,
        draw: Option<Vec<[u8; 3]>>,
    },
    /// The brightness, and the tone when both ends have one, move together.
    Ramp {
        from: i64,
        to: i64,
        tones: Option<(Tone, Tone)>,
        time: Duration,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Plan {
    pub(crate) segments: Vec<Segment>,
    /// The level that the light had before a power off: the next power on
    /// comes back to it.
    pub(crate) keep: Option<i64>,
}

/// `None` when the change has nothing to ramp: the server sends it at once.
/// `low` is the lowest brightness of the light. `kept` is the level of the
/// last power off with a transition.
pub(crate) fn plan(
    start: Start,
    want: &Want,
    time: Duration,
    low: i64,
    kept: Option<i64>,
) -> Option<Plan> {
    let on = want.power.unwrap_or(start.on);
    let plan = |segments| {
        Some(Plan {
            segments,
            keep: None,
        })
    };
    match (start.on, on) {
        (false, false) => None,
        (true, false) => {
            let mut segments = Vec::new();
            if !want.look_verbs().is_empty() || want.draw.is_some() {
                segments.push(send(want.look_verbs(), want.draw.clone()));
            }
            segments.push(ramp(start.brightness, low, None, time));
            segments.push(send(vec![Verb::Power(false)], None));
            Some(Plan {
                segments,
                keep: Some(start.brightness),
            })
        }
        (false, true) => {
            let to = want
                .brightness
                .or(kept)
                .unwrap_or(start.brightness)
                .max(low);
            let mut verbs = vec![Verb::Brightness(low), Verb::Power(true)];
            verbs.extend(want.look_verbs());
            plan(vec![
                send(verbs, want.draw.clone()),
                ramp(low, to, None, time),
            ])
        }
        (true, true) => {
            let to = want.brightness.unwrap_or(start.brightness);
            let tones = match (start.tone, want.tone) {
                (Some(from), Some(target)) if from.mix(target, 0.0).is_some() => {
                    Some((from, target))
                }
                _ => None,
            };
            if let (true, false, Some(Tone::Rgb(from)), Some(main)) =
                (want.plays_a_look(), start.look, start.tone, want.main)
            {
                return plan(vec![
                    ramp(
                        start.brightness,
                        to,
                        Some((Tone::Rgb(from), Tone::Rgb(main))),
                        time,
                    ),
                    send(want.look_verbs(), want.draw.clone()),
                ]);
            }
            let dims =
                want.plays_a_look() || (want.tone.is_some() && (start.look || tones.is_none()));
            if dims {
                let half = time / 2;
                return plan(vec![
                    ramp(start.brightness, low, None, half),
                    send(want.look_verbs(), want.draw.clone()),
                    ramp(low, to, None, half),
                ]);
            }
            if to == start.brightness && tones.is_none() {
                return None;
            }
            plan(vec![ramp(start.brightness, to, tones, time)])
        }
    }
}

fn send(verbs: Vec<Verb>, draw: Option<Vec<[u8; 3]>>) -> Segment {
    Segment::Send { verbs, draw }
}

fn ramp(from: i64, to: i64, tones: Option<(Tone, Tone)>, time: Duration) -> Segment {
    Segment::Ramp {
        from,
        to,
        tones,
        time,
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::indexing_slicing)]

    use super::*;

    const TIME: Duration = Duration::from_secs(2);
    const RED: Tone = Tone::Rgb([255, 0, 0]);
    const BLUE: Tone = Tone::Rgb([0, 0, 255]);

    fn lit(look: bool) -> Start {
        Start {
            on: true,
            brightness: 80,
            tone: Some(RED),
            look,
        }
    }

    fn want(verbs: Vec<Verb>) -> Want {
        Want::of(verbs, None)
    }

    #[test]
    fn a_color_and_a_level_ramp_together() {
        let plan = plan(
            lit(false),
            &want(vec![Verb::Color([0, 0, 255]), Verb::Brightness(40)]),
            TIME,
            1,
            None,
        )
        .unwrap();
        assert_eq!(plan.segments, vec![ramp(80, 40, Some((RED, BLUE)), TIME)]);
        assert_eq!(RED.mix(BLUE, 0.5), Some(Tone::Rgb([128, 0, 128])));
    }

    #[test]
    fn a_scene_and_a_color_after_a_scene_dim_through_the_change() {
        let scene = plan(
            lit(false),
            &want(vec![Verb::Scene("2867".to_owned())]),
            TIME,
            1,
            None,
        )
        .unwrap();
        assert_eq!(scene.segments[0], ramp(80, 1, None, TIME / 2));
        assert_eq!(
            scene.segments[1],
            send(vec![Verb::Scene("2867".to_owned())], None)
        );
        assert_eq!(scene.segments[2], ramp(1, 80, None, TIME / 2));
        let solid = plan(
            lit(true),
            &want(vec![Verb::Color([0, 0, 255])]),
            TIME,
            1,
            None,
        )
        .unwrap();
        assert_eq!(solid.segments.len(), 3);
        let white = plan(
            lit(false),
            &want(vec![Verb::ColorTemp(3000)]),
            TIME,
            1,
            None,
        )
        .unwrap();
        assert_eq!(white.segments.len(), 3);
    }

    #[test]
    fn a_solid_color_ramps_to_the_main_color_of_the_look_before_it() {
        let mut scene = want(vec![Verb::Scene("2867".to_owned())]);
        scene.main = Some([0, 0, 255]);
        let plan = plan(lit(false), &scene, TIME, 1, None).unwrap();
        assert_eq!(
            plan.segments,
            vec![
                ramp(80, 80, Some((RED, BLUE)), TIME),
                send(vec![Verb::Scene("2867".to_owned())], None)
            ]
        );
    }

    #[test]
    fn the_main_color_is_the_one_that_most_colors_are_near() {
        let drawing = [[0, 0, 0], [250, 0, 0], [240, 10, 0], [0, 0, 255], [0, 0, 0]];
        assert_eq!(main(&drawing), Some([245, 5, 0]));
        assert_eq!(main(&[[0, 0, 0]]), None);
        assert_eq!(main(&[[0, 255, 0], [0, 0, 255]]), Some([0, 255, 0]));
    }

    #[test]
    fn a_power_off_keeps_the_level_and_a_power_on_comes_back_to_it() {
        let off = plan(lit(false), &want(vec![Verb::Power(false)]), TIME, 1, None).unwrap();
        assert_eq!(off.keep, Some(80));
        assert_eq!(
            off.segments,
            vec![
                ramp(80, 1, None, TIME),
                send(vec![Verb::Power(false)], None)
            ]
        );
        let dark = Start {
            on: false,
            brightness: 1,
            ..lit(false)
        };
        let on = plan(dark, &want(vec![Verb::Power(true)]), TIME, 1, Some(80)).unwrap();
        assert_eq!(
            on.segments,
            vec![
                send(vec![Verb::Brightness(1), Verb::Power(true)], None),
                ramp(1, 80, None, TIME)
            ]
        );
        assert!(plan(dark, &want(vec![Verb::Color([0, 0, 255])]), TIME, 1, None).is_none());
    }

    #[test]
    fn a_change_that_moves_nothing_goes_at_once() {
        assert!(plan(lit(false), &want(vec![Verb::Brightness(80)]), TIME, 1, None).is_none());
        assert!(plan(lit(false), &want(vec![Verb::Power(true)]), TIME, 1, None).is_none());
    }
}
