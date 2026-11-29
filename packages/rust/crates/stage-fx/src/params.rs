//! The parameters of a layer, as the effect reads them.
//!
//! The host checks each value against the manifest and fills the defaults
//! before `stage_create`, so a getter finds every declared key. A getter
//! returns a neutral value for a key that the manifest does not declare.

use serde::de::DeserializeOwned;
use serde_json::{Map, Value};

use crate::abi::{Event, count};
use crate::check::numbers;
use crate::color::{BLACK, Rgb, hex};
use crate::frame::Palette;
use crate::manifest::Band;
use crate::music;

/// The parameters of one layer.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Params(pub Map<String, Value>);

impl Params {
    /// Parses a JSON object.
    ///
    /// # Errors
    ///
    /// The parse error, or a sentence when the value is not an object.
    pub fn from_json(json: &[u8]) -> Result<Self, String> {
        match serde_json::from_slice(json).map_err(|e| e.to_string())? {
            Value::Object(m) => Ok(Self(m)),
            _ => Err("params must be a JSON object".to_owned()),
        }
    }

    /// Deserializes the whole object into a struct of the effect.
    ///
    /// # Errors
    ///
    /// The error of `serde_json`.
    pub fn parse<T: DeserializeOwned>(&self) -> Result<T, String> {
        serde_json::from_value(Value::Object(self.0.clone())).map_err(|e| e.to_string())
    }

    /// The raw value: the getter of a `json` parameter.
    #[must_use]
    pub fn get(&self, key: &str) -> Option<&Value> {
        self.0.get(key)
    }

    /// A `number`. 0 when missing.
    #[must_use]
    #[allow(clippy::cast_possible_truncation)]
    pub fn number(&self, key: &str) -> f32 {
        self.get(key).and_then(Value::as_f64).unwrap_or(0.0) as f32
    }

    /// An `integer`. 0 when missing.
    #[must_use]
    #[allow(clippy::cast_possible_truncation)]
    pub fn integer(&self, key: &str) -> i64 {
        self.get(key).and_then(Value::as_f64).unwrap_or(0.0) as i64
    }

    /// A `bool`. `false` when missing.
    #[must_use]
    pub fn flag(&self, key: &str) -> bool {
        self.get(key).and_then(Value::as_bool).unwrap_or(false)
    }

    /// An `enum`, or any text. Empty when missing.
    #[must_use]
    pub fn text(&self, key: &str) -> &str {
        self.get(key).and_then(Value::as_str).unwrap_or("")
    }

    /// A `band`. [`Band::Rms`] when missing.
    #[must_use]
    pub fn band(&self, key: &str) -> Band {
        Band::from_name(self.text(key)).unwrap_or(Band::Rms)
    }

    /// A `color`. Position 0 of the palette when missing.
    #[must_use]
    pub fn color(&self, key: &str) -> ColorSpec {
        self.get(key)
            .map_or(ColorSpec::Palette(0.0), ColorSpec::from_json)
    }

    /// A `colors`. Empty when missing.
    #[must_use]
    pub fn colors(&self, key: &str) -> Vec<ColorSpec> {
        self.get(key)
            .and_then(Value::as_array)
            .map(|xs| xs.iter().map(ColorSpec::from_json).collect())
            .unwrap_or_default()
    }

    /// An `event`. The kind `beat` when missing.
    #[must_use]
    pub fn event(&self, key: &str) -> EventSource {
        self.get(key).map_or_else(
            || EventSource::Kind("beat".to_owned()),
            EventSource::from_json,
        )
    }

    /// A `times`. Empty when missing.
    #[must_use]
    pub fn times(&self, key: &str) -> Vec<(f64, f64)> {
        pairs(self.get(key))
    }

    /// A `light`. [`LightRef::Cycle`] when missing.
    #[must_use]
    pub fn light(&self, key: &str) -> LightRef {
        match self.get(key) {
            None => LightRef::Cycle,
            Some(Value::String(s)) => match s.as_str() {
                "center" => LightRef::Center,
                "cycle" => LightRef::Cycle,
                _ => LightRef::Device(s.clone()),
            },
            Some(v) => LightRef::At(vector(v)),
        }
    }

    /// A `vector`. `[0, 0, 0]` when missing.
    #[must_use]
    pub fn vector(&self, key: &str) -> [f32; 3] {
        self.get(key).map_or([0.0; 3], vector)
    }
}

#[allow(clippy::cast_possible_truncation)]
fn vector(v: &Value) -> [f32; 3] {
    numbers::<3>(v).map_or([0.0; 3], |p| p.map(|x| x as f32))
}

fn pairs(v: Option<&Value>) -> Vec<(f64, f64)> {
    v.and_then(Value::as_array)
        .map(|xs| {
            xs.iter()
                .filter_map(numbers::<2>)
                .map(|[a, b]| (a, b))
                .collect()
        })
        .unwrap_or_default()
}

/// A color: fixed, or a position in the palette of the frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ColorSpec {
    /// A fixed color, from `#rrggbb`.
    Fixed(Rgb),
    /// A position 0 to 1 in the palette.
    Palette(f32),
}

impl ColorSpec {
    /// The color of a JSON value. Anything that is not a color reads as
    /// position 0.
    #[must_use]
    #[allow(clippy::cast_possible_truncation)]
    pub fn from_json(v: &Value) -> Self {
        match v {
            Value::String(s) => Self::Fixed(hex(s).unwrap_or(BLACK)),
            _ => Self::Palette(v.as_f64().unwrap_or(0.0) as f32),
        }
    }

    /// The color in a palette.
    #[must_use]
    pub fn resolve(&self, palette: &Palette) -> Rgb {
        match self {
            Self::Fixed(c) => *c,
            Self::Palette(x) => palette.sample(*x),
        }
    }
}

/// A place in the room.
#[derive(Debug, Clone, PartialEq)]
pub enum LightRef {
    /// The center of a light.
    Device(String),
    /// The center of the room.
    Center,
    /// The lights of `cycle`, in turn.
    Cycle,
    /// A position, in metres.
    At([f32; 3]),
}

/// What triggers an effect: an event kind, a list, or sung words.
#[derive(Debug, Clone, PartialEq)]
pub enum EventSource {
    /// The events of one kind of the music data, `beat` and `bar` included.
    Kind(String),
    /// Events at fixed times.
    List(Vec<Event>),
    /// One event at the start of each matching word, and at each time of
    /// `add`.
    Words {
        /// `|`-separated words, matched whole. Empty matches none.
        words: String,
        /// `[t0, end]` of words that the transcription missed.
        add: Vec<(f64, f64)>,
        /// The events, built at the first call of [`EventSource::between`].
        cache: Option<Vec<Event>>,
    },
}

impl EventSource {
    /// The source of a JSON value: see the `event` type of the manifest.
    #[must_use]
    #[allow(clippy::cast_possible_truncation)]
    pub fn from_json(v: &Value) -> Self {
        match v {
            Value::Array(xs) => Self::List(
                xs.iter()
                    .filter_map(Value::as_array)
                    .enumerate()
                    .map(|(i, e)| Event {
                        t: e.first().and_then(Value::as_f64).unwrap_or(0.0),
                        strength: e.get(1).and_then(Value::as_f64).unwrap_or(1.0) as f32,
                        index: count(i),
                    })
                    .collect(),
            ),
            Value::Object(o) => Self::Words {
                words: o
                    .get("words")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_owned(),
                add: pairs(o.get("add")),
                cache: None,
            },
            _ => Self::Kind(v.as_str().unwrap_or("beat").to_owned()),
        }
    }

    /// The events in `(t0, t1]`, in time order.
    pub fn between(&mut self, t0: f64, t1: f64) -> Vec<Event> {
        let inside = |e: &&Event| e.t > t0 && e.t <= t1;
        match self {
            Self::Kind(kind) => music::events(kind, t0, t1),
            Self::List(list) => list.iter().filter(inside).copied().collect(),
            Self::Words { words, add, cache } => {
                let list = cache.get_or_insert_with(|| {
                    let mut l: Vec<Event> = if words.is_empty() {
                        Vec::new()
                    } else {
                        music::words(words, f64::NEG_INFINITY, f64::INFINITY)
                            .into_iter()
                            .map(|w| Event {
                                t: w.t0,
                                strength: 1.0,
                                index: 0,
                            })
                            .collect()
                    };
                    l.extend(add.iter().map(|(t, _)| Event {
                        t: *t,
                        strength: 1.0,
                        index: 0,
                    }));
                    l.sort_by(|a, b| a.t.total_cmp(&b.t));
                    for (i, e) in l.iter_mut().enumerate() {
                        e.index = count(i);
                    }
                    l
                });
                list.iter().filter(inside).copied().collect()
            }
        }
    }
}
