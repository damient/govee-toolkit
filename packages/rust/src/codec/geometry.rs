//! The physical size of a SKU. A measured unit records its own `unit_length_m`.

use std::fmt;

use serde::de::value::MapAccessDeserializer;
use serde::de::{self, MapAccess, Visitor};
use serde::{Deserialize, Deserializer, Serialize};

/// A device file's `geometry:` block, in metres. Each size is above zero.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(untagged)]
#[non_exhaustive]
pub enum Geometry {
    /// A strip or a rope.
    Line {
        /// The lit length.
        length_m: f64,
    },
    /// A panel or another flat shape.
    Surface {
        /// The width.
        width_m: f64,
        /// The height.
        height_m: f64,
    },
    /// Separate lights on one cable, such as a pack of flood lights.
    Chain {
        /// The count of lights, 2 or more.
        units: u32,
        /// The longest cable between two neighbour lights.
        spacing_m: f64,
    },
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Declared {
    length_m: Option<f64>,
    width_m: Option<f64>,
    height_m: Option<f64>,
    units: Option<u32>,
    spacing_m: Option<f64>,
}

impl TryFrom<Declared> for Geometry {
    type Error = String;

    fn try_from(declared: Declared) -> Result<Self, String> {
        let geometry = match declared {
            Declared {
                units: Some(units),
                spacing_m: Some(spacing_m),
                length_m: None,
                width_m: None,
                height_m: None,
            } => Self::Chain { units, spacing_m },
            Declared { units: Some(_), .. }
            | Declared {
                spacing_m: Some(_), ..
            } => {
                return Err("a chain declares `units` and `spacing_m` together, and \
                            no other size"
                    .to_owned());
            }
            Declared {
                length_m: Some(length_m),
                width_m: None,
                height_m: None,
                ..
            } => Self::Line { length_m },
            Declared {
                length_m: None,
                width_m: Some(width_m),
                height_m: Some(height_m),
                ..
            } => Self::Surface { width_m, height_m },
            Declared {
                length_m: None,
                width_m: None,
                height_m: None,
                ..
            } => {
                return Err("declares nothing: give `length_m`, or `width_m` and \
                            `height_m`, or `units` and `spacing_m`, or leave the block out"
                    .to_owned());
            }
            Declared {
                length_m: Some(_), ..
            } => {
                return Err("a line has no width or height; declare `length_m` or the \
                            pair, not both"
                    .to_owned());
            }
            Declared { .. } => {
                return Err("a surface declares `width_m` and `height_m` together".to_owned());
            }
        };
        if let Self::Chain { units, .. } = geometry
            && units < 2
        {
            return Err(format!(
                "`units` is {units}: a chain holds 2 lights or more"
            ));
        }
        let sizes: &[(&str, f64)] = match geometry {
            Self::Line { length_m } => &[("length_m", length_m)],
            Self::Surface { width_m, height_m } => &[("width_m", width_m), ("height_m", height_m)],
            Self::Chain { spacing_m, .. } => &[("spacing_m", spacing_m)],
        };
        for &(field, value) in sizes {
            if !value.is_finite() || value <= 0.0 {
                return Err(format!(
                    "`{field}` is {value}; a size must be finite and above zero"
                ));
            }
        }
        Ok(geometry)
    }
}

impl Geometry {
    /// A line of `length_m` metres. Errors on a length that is not finite or
    /// not above zero.
    pub(crate) fn line(length_m: f64) -> Result<Self, String> {
        Self::try_from(Declared {
            length_m: Some(length_m),
            ..Declared::default()
        })
    }
}

impl<'de> Deserialize<'de> for Geometry {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_map(Shape)
    }
}

/// An error raised inside `visit_map` carries the path and the position.
struct Shape;

impl<'de> Visitor<'de> for Shape {
    type Value = Geometry;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("`length_m`, `width_m` and `height_m`, or `units` and `spacing_m`")
    }

    fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<Geometry, A::Error> {
        let declared = Declared::deserialize(MapAccessDeserializer::new(map))?;
        Geometry::try_from(declared).map_err(de::Error::custom)
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used)]

    use super::Geometry;

    #[derive(Debug, serde::Deserialize)]
    #[serde(deny_unknown_fields)]
    struct File {
        geometry: Geometry,
    }

    fn read(block: &str) -> Result<Geometry, String> {
        serde_norway::from_str::<File>(&format!("geometry: {block}"))
            .map(|file| file.geometry)
            .map_err(|e| e.to_string())
    }

    #[test]
    fn a_line_or_a_surface_reads_as_its_shape() {
        assert_eq!(
            read("{ length_m: 3 }"),
            Ok(Geometry::Line { length_m: 3.0 })
        );
        assert_eq!(
            read("{ width_m: 0.3, height_m: 0.2 }"),
            Ok(Geometry::Surface {
                width_m: 0.3,
                height_m: 0.2
            })
        );
    }

    #[test]
    fn a_chain_reads_its_count_and_its_spacing() {
        assert_eq!(
            read("{ units: 4, spacing_m: 3 }"),
            Ok(Geometry::Chain {
                units: 4,
                spacing_m: 3.0
            })
        );
        for yaml in [
            "{ units: 4 }",
            "{ spacing_m: 3 }",
            "{ units: 1, spacing_m: 3 }",
            "{ units: 4, spacing_m: 0 }",
            "{ units: 4, spacing_m: 3, length_m: 1 }",
        ] {
            assert!(read(yaml).is_err(), "{yaml}");
        }
    }

    #[test]
    fn a_shape_writes_back_the_fields_it_read() {
        let line = serde_json::to_value(Geometry::Line { length_m: 3.0 }).expect("serializes");
        assert_eq!(line, serde_json::json!({ "length_m": 3.0 }));
    }

    #[test]
    fn a_shape_that_mixes_or_misses_a_size_is_refused() {
        for yaml in ["{}", "{ length_m: 3, width_m: 1 }", "{ width_m: 1 }"] {
            assert!(read(yaml).is_err(), "{yaml}");
        }
    }

    #[test]
    fn a_size_at_or_below_zero_is_refused_by_name_and_place() {
        let refused = read("{ length_m: 0 }").expect_err("zero is no length");
        assert!(refused.contains("geometry: `length_m` is 0"), "{refused}");
        assert!(refused.contains(" at line 1 column "), "{refused}");
        let refused = read("{ width_m: 0.3, height_m: .nan }").expect_err("NaN is no height");
        assert!(refused.contains("`height_m`"), "{refused}");
    }

    #[test]
    fn a_field_the_block_does_not_know_is_refused() {
        assert!(read("{ length_m: 3, depth_m: 1 }").is_err());
    }
}
