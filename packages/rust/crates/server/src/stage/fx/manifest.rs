//! The manifest of an effect module, and the checks of a parameter value.
//!
//! The guest builds the manifest with these types. The host reads it with the
//! same types and runs the same checks, so the two sides cannot disagree.

use std::fmt;

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// The kind of a pixel, from the fixture that holds it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// One pixel: a bulb, or a light whose device file gives no pixel count.
    Bulb,
    /// The segment grid of a lamp, in ring order.
    Lamp,
    /// A strip, its pixels spread along its path.
    Strip,
    /// Any other light: its pixels all sit at its position.
    Point,
}

impl Kind {
    /// The name of the kind in JSON and in a script.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Bulb => "bulb",
            Self::Lamp => "lamp",
            Self::Strip => "strip",
            Self::Point => "point",
        }
    }
}

/// A band of the `series` of the music data.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Band {
    /// `sub`.
    Sub,
    /// `bass`.
    Bass,
    /// `lowmid`.
    Lowmid,
    /// `mid`.
    Mid,
    /// `high`.
    High,
    /// `rms`.
    Rms,
    /// `centroid`.
    Centroid,
    /// `voice`.
    Voice,
}

impl Band {
    /// Every band, in the order of the frame state.
    pub const ALL: [Band; 8] = [
        Self::Sub,
        Self::Bass,
        Self::Lowmid,
        Self::Mid,
        Self::High,
        Self::Rms,
        Self::Centroid,
        Self::Voice,
    ];

    /// The place of the band in [`Band::ALL`] and in [`Bands`](super::Bands).
    #[must_use]
    pub fn index(self) -> usize {
        self as usize
    }

    /// The key of the band in `series`.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Sub => "sub",
            Self::Bass => "bass",
            Self::Lowmid => "lowmid",
            Self::Mid => "mid",
            Self::High => "high",
            Self::Rms => "rms",
            Self::Centroid => "centroid",
            Self::Voice => "voice",
        }
    }

    /// The band of a key of `series`.
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|b| b.name() == name)
    }
}

/// The type of a parameter. `docs/stage.md`, "Manifest", gives the values.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ParamType {
    /// A number, inside `min` and `max`.
    Number,
    /// An integer, inside `min` and `max`.
    Integer,
    /// `true` or `false`.
    Bool,
    /// One of `options`.
    Enum,
    /// `#rrggbb`, or a position 0 to 1 in the palette.
    Color,
    /// A list of `color`.
    Colors,
    /// A band of `series`.
    Band,
    /// An event kind, `[[t, strength], ...]`, or `{ words, add }`.
    Event,
    /// `[[t0, t1], ...]`.
    Times,
    /// A device id, `center`, `cycle`, or `[x, y, z]`.
    Light,
    /// `[x, y, z]`.
    Vector,
    /// Any text, the empty text included.
    Text,
    /// Any JSON value.
    Json,
}

/// One parameter of an effect.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ParamSpec {
    /// The key in `params` of a layer.
    pub key: String,
    /// The type of the value.
    #[serde(rename = "type")]
    pub ty: ParamType,
    /// The value when the layer gives none. It must pass [`ParamSpec::check`].
    /// `null`, or no `default` in a script, is the unset value.
    #[serde(default)]
    pub default: Value,
    /// `true` lets the value be unset: `null` in a layer, `nil` in the
    /// script.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub optional: bool,
    /// The lowest value of a `number` or an `integer`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min: Option<f64>,
    /// The highest value of a `number` or an `integer`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max: Option<f64>,
    /// The step of the control in the inspector. The host does not check it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub step: Option<f64>,
    /// The values of an `enum`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub options: Vec<String>,
    /// The label of the control. The inspector shows the key without one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
}

impl ParamSpec {
    /// A parameter of type `ty` with its default.
    pub fn new(key: impl Into<String>, ty: ParamType, default: impl Into<Value>) -> Self {
        Self {
            key: key.into(),
            ty,
            default: default.into(),
            optional: false,
            min: None,
            max: None,
            step: None,
            options: Vec::new(),
            label: None,
        }
    }

    /// A `number`.
    pub fn number(key: impl Into<String>, default: f64) -> Self {
        Self::new(key, ParamType::Number, default)
    }

    /// An `integer`.
    pub fn integer(key: impl Into<String>, default: i64) -> Self {
        Self::new(key, ParamType::Integer, default)
    }

    /// A `bool`.
    pub fn bool(key: impl Into<String>, default: bool) -> Self {
        Self::new(key, ParamType::Bool, default)
    }

    /// An `enum` over `options`. The default must be one of them.
    pub fn choice(key: impl Into<String>, default: &str, options: &[&str]) -> Self {
        let mut p = Self::new(key, ParamType::Enum, default);
        p.options = options.iter().map(|s| (*s).to_owned()).collect();
        p
    }

    /// A `band`.
    pub fn band(key: impl Into<String>, default: Band) -> Self {
        Self::new(key, ParamType::Band, default.name())
    }

    /// An `event`, with an event kind as the default.
    pub fn event(key: impl Into<String>, default: &str) -> Self {
        Self::new(key, ParamType::Event, default)
    }

    /// A `color`, with a position in the palette as the default.
    pub fn color(key: impl Into<String>, default: f64) -> Self {
        Self::new(key, ParamType::Color, default)
    }

    /// Sets `min` and `max`.
    #[must_use]
    pub fn range(mut self, min: f64, max: f64) -> Self {
        self.min = Some(min);
        self.max = Some(max);
        self
    }

    /// Sets `step`.
    #[must_use]
    pub fn step(mut self, step: f64) -> Self {
        self.step = Some(step);
        self
    }

    /// Lets the value be unset.
    #[must_use]
    pub fn optional(mut self) -> Self {
        self.optional = true;
        self
    }

    /// Sets `label`.
    #[must_use]
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Checks a value against the type and the range of the parameter.
    ///
    /// # Errors
    ///
    /// A sentence that says what is wrong with the value.
    pub fn check(&self, v: &Value) -> Result<(), String> {
        super::check::value(self, v)
    }
}

/// One effect of a module.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EffectManifest {
    /// The id, unique in the module. A layer names `<module id>/<effect id>`.
    pub id: String,
    /// The name that the inspector shows.
    pub name: String,
    /// The pixel kinds that the effect paints when the layer gives none.
    /// Empty paints every kind.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub kinds: Vec<Kind>,
    /// The parameters, in the order of the inspector.
    #[serde(default)]
    pub params: Vec<ParamSpec>,
}

impl EffectManifest {
    /// An effect with no kind and no parameter.
    pub fn new(id: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            kinds: Vec::new(),
            params: Vec::new(),
        }
    }

    /// Sets the default kinds.
    #[must_use]
    pub fn kinds(mut self, kinds: &[Kind]) -> Self {
        self.kinds = kinds.to_vec();
        self
    }

    /// Adds a parameter.
    #[must_use]
    pub fn param(mut self, param: ParamSpec) -> Self {
        self.params.push(param);
        self
    }
}

/// The manifest of a module: the table that its script returns, without
/// the functions.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Manifest {
    /// The module id: lowercase ASCII letters, digits and `-`, 1 to 64.
    pub id: String,
    /// The name that the Library shows.
    pub name: String,
    /// The version of the module, for the user.
    pub version: String,
    /// The effects, in the order of the module.
    pub effects: Vec<EffectManifest>,
}

impl Manifest {
    /// The effect with this id, and its index in `effects`.
    #[must_use]
    pub fn effect(&self, id: &str) -> Option<(usize, &EffectManifest)> {
        self.effects.iter().enumerate().find(|(_, e)| e.id == id)
    }

    /// Checks the manifest: the ids, the parameters and their
    /// defaults.
    ///
    /// # Errors
    ///
    /// The first problem that it finds.
    pub fn check(&self) -> Result<(), ManifestError> {
        let fail = |s: String| Err(ManifestError(s));
        if !is_id(&self.id) {
            return fail(format!("module id {:?} is not a valid id", self.id));
        }
        if self.effects.is_empty() {
            return fail("the module declares no effect".to_owned());
        }
        for (i, e) in self.effects.iter().enumerate() {
            if !is_id(&e.id) {
                return fail(format!("effect id {:?} is not a valid id", e.id));
            }
            if self.effects.iter().take(i).any(|o| o.id == e.id) {
                return fail(format!("effect id {:?} is declared twice", e.id));
            }
            for (j, p) in e.params.iter().enumerate() {
                if p.key.is_empty() || e.params.iter().take(j).any(|o| o.key == p.key) {
                    return fail(format!(
                        "{}: parameter key {:?} is empty or twice",
                        e.id, p.key
                    ));
                }
                if let (Some(lo), Some(hi)) = (p.min, p.max)
                    && lo > hi
                {
                    return fail(format!("{}.{}: min is above max", e.id, p.key));
                }
                if p.ty == ParamType::Enum && p.options.is_empty() {
                    return fail(format!("{}.{}: an enum needs options", e.id, p.key));
                }
                if let Err(why) = p.check(&p.default) {
                    return fail(format!("{}.{}: the default is wrong: {why}", e.id, p.key));
                }
            }
        }
        Ok(())
    }
}

/// A problem in a [`Manifest`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ManifestError(pub String);

impl fmt::Display for ManifestError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for ManifestError {}

/// `true` for an id: lowercase ASCII letters, digits and `-`, 1 to 64
/// characters. Module ids, effect ids and the ids of the work folder share
/// the rule.
#[must_use]
pub fn is_id(s: &str) -> bool {
    (1..=64).contains(&s.len())
        && s.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

#[cfg(test)]
mod tests {
    use super::Band;

    #[test]
    fn a_band_index_is_its_place_in_all() {
        for b in Band::ALL {
            assert_eq!(Band::ALL.get(b.index()), Some(&b));
        }
    }
}
