//! The values that `POST /api/apply` and a cue of Stage set on a light, and
//! the send of them over [`MODE`].

use govee_toolkit::{
    Applied, Args, DeviceId, Devices, Drawing, Filter, Govee, Outcome, Painting, Resolution,
    Supported, Verb,
};
use serde::{Deserialize, Serialize};

use crate::devices::MODE;
use crate::studio::Hex;

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(untagged)]
pub(crate) enum Zones {
    Listed(Listed),
    Every(Every),
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Listed {
    /// Zero-based.
    pub(crate) zones: Vec<u16>,
    pub(crate) color: Hex,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Every {
    /// As many as `features.segments`.
    pub(crate) colors: Vec<Hex>,
}

impl Zones {
    fn is_empty(&self) -> bool {
        match self {
            Self::Listed(listed) => listed.zones.is_empty(),
            Self::Every(every) => every.colors.is_empty(),
        }
    }

    fn painting(self, gradient: bool) -> Painting {
        let (zones, colors, resolution) = match self {
            Self::Listed(Listed { zones, color }) => {
                (Some(zones), vec![color.rgb()], Resolution::default())
            }
            Self::Every(Every { colors }) => {
                // An exact count: the mask spreads no color.
                let count = u16::try_from(colors.len()).unwrap_or(u16::MAX);
                let colors = colors.iter().map(Hex::rgb).collect();
                (None, colors, Resolution::Exact(count))
            }
        };
        Painting {
            zones,
            colors,
            resolution,
            gradient,
        }
    }
}

/// The values of a change. Every key is optional.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Set {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) power: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) brightness: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) color: Option<Hex>,
    /// In kelvin.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) color_temp: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) segment: Option<Zones>,
    /// With `segment`, the paint carries it, and `None` sets it off.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) gradient: Option<bool>,
    /// A name or a code of the cached scene library of each model.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) scene: Option<String>,
    /// With `scene`, the turn of its colors in degrees: a `hue` of its
    /// `tones`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) hue: Option<u16>,
    /// One color per LED of the `draw` entry, sent after the other changes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) draw: Option<Vec<Hex>>,
}

impl Set {
    /// Why the values cannot go together, whatever the light.
    pub(crate) fn refusal(&self) -> Option<&'static str> {
        if self.hue.is_some() && self.scene.is_none() {
            return Some("`hue` needs a `scene`");
        }
        if self.segment.as_ref().is_some_and(Zones::is_empty) {
            return Some("`segment` names no zone");
        }
        if self.draw.as_ref().is_some_and(Vec::is_empty) {
            return Some("`draw` is empty");
        }
        None
    }

    /// How many of `color`, `color_temp`, `segment`, `scene` and `draw` it
    /// gives.
    pub(crate) fn looks(&self) -> usize {
        [
            self.color.is_some(),
            self.color_temp.is_some(),
            self.segment.is_some(),
            self.scene.is_some(),
            self.draw.is_some(),
        ]
        .into_iter()
        .filter(|given| *given)
        .count()
    }

    /// The look keys alone: the keys of [`Set::looks`], and `hue`.
    pub(crate) fn look(&self) -> Self {
        Self {
            color: self.color.clone(),
            color_temp: self.color_temp,
            segment: self.segment.clone(),
            scene: self.scene.clone(),
            hue: self.hue,
            draw: self.draw.clone(),
            ..Self::default()
        }
    }

    /// `true` when it gives no value.
    pub(crate) fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    /// `true` for a scene of the device or a drawing: the device keeps
    /// playing it after the sender stops.
    pub(crate) fn stored(&self) -> bool {
        self.scene.is_some() || self.draw.is_some()
    }

    /// The first key that a light with `supported` does not take, with the
    /// reason.
    pub(crate) fn unsupported(&self, s: &Supported) -> Option<(&'static str, String)> {
        let within =
            |range: Option<[i64; 2]>, x: i64| range.is_some_and(|[lo, hi]| (lo..=hi).contains(&x));
        let none = || "has no entry on lan".to_owned();
        if self.power.is_some() && !s.power {
            return Some(("power", none()));
        }
        if let Some(b) = self.brightness
            && !within(s.brightness, b)
        {
            return Some(("brightness", range(s.brightness)));
        }
        if self.color.is_some() && !s.color {
            return Some(("color", none()));
        }
        if let Some(k) = self.color_temp
            && !within(s.color_temp, k)
        {
            return Some(("color_temp", range(s.color_temp)));
        }
        if let Some(segment) = &self.segment {
            let Some(zones) = s.segments.map(|segments| segments.zones) else {
                return Some(("segment", none()));
            };
            let fits = match segment {
                Zones::Listed(listed) => listed.zones.iter().all(|z| usize::from(*z) < zones),
                Zones::Every(every) => every.colors.len() == zones,
            };
            if !fits {
                return Some(("segment", format!("must stay inside {zones} zones")));
            }
        }
        if self.gradient.is_some() && !(s.gradient && s.segments.is_some()) {
            return Some(("gradient", none()));
        }
        if self.scene.is_some() && s.scene.is_empty() && !s.scene_builtin {
            return Some(("scene", none()));
        }
        if let Some(draw) = &self.draw {
            match s.draw {
                None => return Some(("draw", none())),
                Some(cells) if draw.len() > cells => {
                    return Some(("draw", format!("takes {cells} colors at most")));
                }
                Some(_) => {}
            }
        }
        None
    }

    /// The verbs, in the order that `POST /api/apply` sends them. `draw` is
    /// not a verb: [`send`] draws it after them.
    pub(crate) fn verbs(&self) -> Vec<Verb> {
        let mut verbs = Vec::new();
        verbs.extend(self.power.map(Verb::Power));
        verbs.extend(self.brightness.map(Verb::Brightness));
        verbs.extend(self.color.as_ref().map(|hex| Verb::Color(hex.rgb())));
        verbs.extend(self.color_temp.map(Verb::ColorTemp));
        match &self.segment {
            Some(segment) => verbs.push(Verb::Segment(
                segment.clone().painting(self.gradient.unwrap_or(false)),
            )),
            None => verbs.extend(self.gradient.map(Verb::Gradient)),
        }
        verbs.extend(self.scene.clone().map(|scene| match self.hue {
            Some(hue) if hue != 0 => Verb::SceneHue(scene, hue),
            _ => Verb::Scene(scene),
        }));
        verbs
    }

    pub(crate) fn colors(&self) -> Option<Vec<[u8; 3]>> {
        self.draw
            .as_ref()
            .map(|draw| draw.iter().map(Hex::rgb).collect())
    }
}

fn range(range: Option<[i64; 2]>) -> String {
    match range {
        Some([lo, hi]) => format!("must be {lo} to {hi}"),
        None => "has no entry on lan".to_owned(),
    }
}

/// Applies `verbs` to `ids` over [`MODE`], then draws `colors`. A device
/// that fails a verb gets no drawing. When a device fails, the others go
/// ahead.
///
/// # Errors
///
/// The SDK did not start or did not resolve `ids`: nothing was sent.
pub(crate) async fn send(
    govee: &Govee,
    ids: Vec<DeviceId>,
    verbs: Vec<Verb>,
    colors: Option<&[[u8; 3]]>,
) -> govee_toolkit::Result<(Applied, Vec<Outcome<()>>)> {
    let devices = govee.devices(Filter::ids(ids), Some(MODE)).await?;
    let behind = !verbs.is_empty();
    let applied = devices.apply(verbs).await;
    let drawn = match colors {
        Some(colors) => draw_each(&devices, &applied, colors, behind).await,
        None => Vec::new(),
    };
    Ok((applied, drawn))
}

/// A member that failed a verb gets `Ok`: `applied` holds its failure.
/// `behind`: the drawing follows the verbs of `applied`, so it waits the
/// command gap of each device.
async fn draw_each(
    devices: &Devices<'_>,
    applied: &Applied,
    colors: &[[u8; 3]],
    behind: bool,
) -> Vec<Outcome<()>> {
    let cells: Vec<u16> = (0..u16::try_from(colors.len()).unwrap_or(u16::MAX)).collect();
    let args = Args::new();
    let drawing = Drawing {
        cells: Some(&cells),
        colors,
        resolution: Resolution::default(),
        args: &args,
    };
    let skip: Vec<&DeviceId> = applied.failures().map(|(id, _)| id).collect();
    devices
        .each(|handle| {
            let skipped = skip.contains(&handle.id());
            async move {
                if skipped {
                    return Ok(());
                }
                if behind {
                    tokio::time::sleep(handle.command_gap()?).await;
                }
                handle.draw(&drawing).await.map(drop)
            }
        })
        .await
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use serde_json::json;

    use super::*;

    fn set(value: serde_json::Value) -> Set {
        serde_json::from_value(value).unwrap()
    }

    #[test]
    fn a_set_refuses_an_unknown_key_and_counts_its_looks() {
        assert!(serde_json::from_value::<Set>(json!({ "ids": [] })).is_err());
        assert_eq!(
            set(json!({ "color": "#ff0000", "draw": ["#000000"] })).looks(),
            2
        );
        assert_eq!(set(json!({ "power": true, "gradient": true })).looks(), 0);
        assert!(set(json!({})).is_empty());
        assert_eq!(
            set(json!({ "hue": 30 })).refusal(),
            Some("`hue` needs a `scene`")
        );
    }

    #[test]
    fn the_apply_body_keeps_its_ids_and_music_beside_the_values() {
        use crate::apply::Apply;
        assert!(serde_json::from_value::<Apply>(json!({ "ids": ["a"], "power": true })).is_ok());
        assert!(serde_json::from_value::<Apply>(json!({ "ids": ["a"], "bogus": 1 })).is_err());
        assert!(serde_json::from_value::<Apply>(json!({ "power": true })).is_err());
    }

    #[test]
    fn a_light_without_the_entry_refuses_the_value() {
        let bulb = Supported::of(crate::facts::device("H6008").unwrap(), MODE);
        let on = set(json!({ "power": true, "brightness": 50, "color": "#ffffff" }));
        assert_eq!(on.unsupported(&bulb), None);
        let dark = set(json!({ "brightness": 0 }));
        assert_eq!(dark.unsupported(&bulb).unwrap().0, "brightness");
        let drawn = set(json!({ "draw": ["#ffffff"] }));
        assert_eq!(drawn.unsupported(&bulb).unwrap().0, "draw");
    }
}
