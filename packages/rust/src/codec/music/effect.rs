//! How the phone controller drives one effect: the fields of the single music
//! frame that it offers, or the controls and the tail of the chunked transfer.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::formula::Formula;
use crate::codec::error::{Error, Result};

/// The name that a formula reads for the LED count.
pub const LEDS: &str = "leds";

/// What a control of `controls.yaml` holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ControlKind {
    /// A whole number, in the range that the effect gives.
    Int,
    /// 0 or 1.
    Switch,
    /// One value of [`Control::options`].
    Choice,
    /// One color, packed as `0xRRGGBB`. A tail gives it as three bytes.
    Rgb,
}

/// One value of a [`ControlKind::Choice`].
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Choice {
    /// What the tail reads.
    pub value: i64,
    /// By language code. `en` is always present.
    pub names: BTreeMap<String, String>,
}

/// One control of `controls.yaml`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Control {
    /// What the control holds.
    pub kind: ControlKind,
    /// By language code. `en` is always present.
    pub names: BTreeMap<String, String>,
    /// Empty unless the kind is [`ControlKind::Choice`].
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub options: Vec<Choice>,
}

/// The fields of the single music frame that the phone controller offers for
/// an effect.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct FrameControls {
    /// The choice between on the beat and in fades.
    pub soft: bool,
    /// The color to impose.
    pub color: bool,
}

/// The color list of a transfer.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ColorList {
    /// The fewest and the most colors, both inclusive.
    pub range: [usize; 2],
    /// What goes out when the caller gives no color.
    pub default: Vec<[u8; 3]>,
}

/// One control of a transfer.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Param {
    /// A key of `controls.yaml`.
    pub control: String,
    /// Only on a [`ControlKind::Int`]. Each bound can read `leds`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub range: Option<[Formula; 2]>,
    /// Can read `leds`.
    pub default: Formula,
}

/// The chunked transfer that an effect needs before the frame that plays it.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Transfer {
    /// The color list that the body starts with.
    pub colors: ColorList,
    /// In the order of the phone controller.
    #[serde(default)]
    pub params: Vec<Param>,
    /// One formula per byte after the colors. A formula that is only the name
    /// of a [`ControlKind::Rgb`] control gives three bytes.
    pub tail: Vec<Formula>,
}

/// A [`Param`] with its bounds and its default worked out for one LED count.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Resolved {
    /// A key of `controls.yaml`.
    pub control: String,
    /// What the control holds.
    pub kind: ControlKind,
    /// Inclusive.
    pub min: i64,
    /// Inclusive.
    pub max: i64,
    /// In `min..=max`.
    pub default: i64,
}

impl Transfer {
    /// Each param, with `leds` in its formulas. A [`ControlKind::Choice`]
    /// takes the lowest and the highest option as its bounds.
    ///
    /// # Errors
    ///
    /// [`Error::MusicParam`] for a formula that cannot be worked out, `leds`
    /// `None` where one reads it included, and for a default out of bounds.
    pub fn resolve(
        &self,
        effect: &str,
        controls: &BTreeMap<String, Control>,
        leds: Option<i64>,
    ) -> Result<Vec<Resolved>> {
        let fail = |reason: String| Error::MusicParam {
            effect: effect.to_owned(),
            reason,
        };
        let only_leds = |name: &str| (name == LEDS).then_some(leds).flatten();
        self.params
            .iter()
            .map(|param| {
                let control = controls
                    .get(&param.control)
                    .ok_or_else(|| fail(format!("no control `{}`", param.control)))?;
                let (min, max) = match (&param.range, control.kind) {
                    (Some([low, high]), _) => (
                        low.eval(&only_leds).map_err(fail)?,
                        high.eval(&only_leds).map_err(fail)?,
                    ),
                    (None, ControlKind::Switch) => (0, 1),
                    (None, ControlKind::Rgb) => (0, 0xFF_FFFF),
                    (None, ControlKind::Choice) => {
                        let values = control.options.iter().map(|choice| choice.value);
                        (values.clone().min().unwrap_or(0), values.max().unwrap_or(0))
                    }
                    (None, ControlKind::Int) => {
                        return Err(fail(format!("`{}` declares no range", param.control)));
                    }
                };
                let default = param.default.eval(&only_leds).map_err(fail)?;
                if !(min..=max).contains(&default) {
                    return Err(fail(format!(
                        "the default {default} of `{}` is outside {min}..={max}",
                        param.control
                    )));
                }
                Ok(Resolved {
                    control: param.control.clone(),
                    kind: control.kind,
                    min,
                    max,
                    default,
                })
            })
            .collect()
    }

    /// The bytes after the colors. A control that `values` leaves out takes
    /// its default.
    ///
    /// # Errors
    ///
    /// [`Error::MusicParam`] for a value of a control the effect does not
    /// take, a value out of its bounds or not one of its options, and a
    /// formula that gives a byte outside `0..=255`. Also as for
    /// [`Transfer::resolve`].
    pub fn tail(
        &self,
        effect: &str,
        controls: &BTreeMap<String, Control>,
        leds: Option<i64>,
        values: &BTreeMap<String, i64>,
    ) -> Result<Vec<u8>> {
        let fail = |reason: String| Error::MusicParam {
            effect: effect.to_owned(),
            reason,
        };
        let resolved = self.resolve(effect, controls, leds)?;
        if let Some(name) = values
            .keys()
            .find(|name| !resolved.iter().any(|param| &param.control == *name))
        {
            return Err(fail(format!("the effect takes no `{name}`")));
        }
        let mut chosen = BTreeMap::new();
        for param in &resolved {
            let value = values.get(&param.control).copied().unwrap_or(param.default);
            let allowed = match param.kind {
                ControlKind::Choice => controls
                    .get(&param.control)
                    .is_some_and(|control| control.options.iter().any(|c| c.value == value)),
                _ => (param.min..=param.max).contains(&value),
            };
            if !allowed {
                return Err(fail(format!(
                    "{value} is not a value of `{}`",
                    param.control
                )));
            }
            chosen.insert(param.control.as_str(), (param.kind, value));
        }
        let lookup = |name: &str| match name {
            LEDS => leds,
            other => chosen.get(other).map(|(_, value)| *value),
        };
        let mut bytes = Vec::new();
        for formula in &self.tail {
            if let Some((ControlKind::Rgb, packed)) =
                formula.bare_name().and_then(|name| chosen.get(name))
            {
                bytes.extend_from_slice(&packed.to_be_bytes()[5..]);
                continue;
            }
            let value = formula.eval(&lookup).map_err(fail)?;
            let byte = u8::try_from(value).map_err(|_| {
                fail(format!(
                    "`{}` gives {value}, outside 0..=255",
                    formula.text()
                ))
            })?;
            bytes.push(byte);
        }
        Ok(bytes)
    }

    /// The color list to send: `colors`, or the list of the library when
    /// `colors` is empty.
    ///
    /// # Errors
    ///
    /// [`Error::MusicParam`] for a list whose length is outside
    /// [`ColorList::range`].
    pub fn colors(&self, effect: &str, colors: &[[u8; 3]]) -> Result<Vec<[u8; 3]>> {
        let colors = if colors.is_empty() {
            &self.colors.default
        } else {
            colors
        };
        let [fewest, most] = self.colors.range;
        if !(fewest..=most).contains(&colors.len()) {
            return Err(Error::MusicParam {
                effect: effect.to_owned(),
                reason: format!("{} colors, outside {fewest}..={most}", colors.len()),
            });
        }
        Ok(colors.to_vec())
    }

    /// What does not hold together, for the load check: an unknown control, a
    /// formula that reads a name it cannot see, an `rgb` control inside a
    /// formula, a range on a control that is not an `int`, or a bad color list.
    pub(super) fn problems(&self, controls: &BTreeMap<String, Control>) -> Vec<String> {
        let mut found = Vec::new();
        let [low, high] = self.colors.range;
        if low == 0 || low > high || !(low..=high).contains(&self.colors.default.len()) {
            found.push("the color list does not hold together".to_owned());
        }
        let own = |name: &str| self.params.iter().find(|param| param.control == name);
        for param in &self.params {
            let Some(control) = controls.get(&param.control) else {
                found.push(format!("no control `{}`", param.control));
                continue;
            };
            if param.range.is_some() != (control.kind == ControlKind::Int) {
                found.push(format!(
                    "`{}`: only an `int` control takes a range",
                    param.control
                ));
            }
            let formulas = param.range.iter().flatten().chain([&param.default]);
            for name in formulas.flat_map(Formula::names) {
                if name != LEDS {
                    found.push(format!(
                        "`{}`: a range or a default reads `{name}`",
                        param.control
                    ));
                }
            }
        }
        for formula in &self.tail {
            let rgb = |name: &str| {
                own(name)
                    .and_then(|param| controls.get(&param.control))
                    .is_some_and(|control| control.kind == ControlKind::Rgb)
            };
            if formula.bare_name().is_some_and(rgb) {
                continue;
            }
            for name in formula.names() {
                if name != LEDS && own(name).is_none() {
                    found.push(format!("the tail reads `{name}`, which no param declares"));
                } else if rgb(name) {
                    found.push(format!(
                        "the tail reads the color `{name}` inside a formula"
                    ));
                }
            }
        }
        found
    }
}
