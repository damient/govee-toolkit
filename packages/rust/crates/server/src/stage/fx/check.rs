//! The check of a parameter value against its [`ParamSpec`].

use serde_json::Value;

use super::color::hex;
use super::manifest::{Band, ParamSpec, ParamType};

pub(crate) fn value(spec: &ParamSpec, v: &Value) -> Result<(), String> {
    if v.is_null() {
        return if spec.optional {
            Ok(())
        } else {
            Err("must be set".to_owned())
        };
    }
    match spec.ty {
        ParamType::Number => {
            let x = v.as_f64().ok_or("must be a number")?;
            range(spec, x)
        }
        ParamType::Integer => {
            let x = v.as_f64().ok_or("must be an integer")?;
            if x.fract() != 0.0 {
                return Err("must be an integer".to_owned());
            }
            range(spec, x)
        }
        ParamType::Bool => v
            .as_bool()
            .map(|_| ())
            .ok_or_else(|| "must be true or false".to_owned()),
        ParamType::Enum => match v.as_str() {
            Some(s) if spec.options.iter().any(|o| o == s) => Ok(()),
            _ => Err(format!("must be one of {}", spec.options.join(", "))),
        },
        ParamType::Color => color(v),
        ParamType::Colors => list(v)?.iter().try_for_each(color),
        ParamType::Band => match v.as_str().and_then(Band::from_name) {
            Some(_) => Ok(()),
            None => Err(
                "must be a band: sub, bass, lowmid, mid, high, rms, centroid or voice".to_owned(),
            ),
        },
        ParamType::Event => event(v),
        ParamType::Times => list(v)?.iter().try_for_each(|p| {
            let [t0, t1] = numbers::<2>(p).ok_or("must hold [t0, t1] pairs")?;
            if t0 <= t1 {
                Ok(())
            } else {
                Err("t0 must not be after t1".to_owned())
            }
        }),
        ParamType::Light => match v {
            Value::String(s) if !s.is_empty() => Ok(()),
            _ => numbers::<3>(v)
                .map(|_| ())
                .ok_or_else(|| "must be a device id, center, cycle or [x, y, z]".to_owned()),
        },
        ParamType::Vector => numbers::<3>(v)
            .map(|_| ())
            .ok_or_else(|| "must be [x, y, z]".to_owned()),
        ParamType::Text => v
            .is_string()
            .then_some(())
            .ok_or_else(|| "must be text".to_owned()),
        ParamType::Json => Ok(()),
    }
}

fn range(spec: &ParamSpec, x: f64) -> Result<(), String> {
    if !x.is_finite() {
        return Err("must be finite".to_owned());
    }
    if let Some(lo) = spec.min
        && x < lo
    {
        return Err(format!("must be {lo} or more"));
    }
    if let Some(hi) = spec.max
        && x > hi
    {
        return Err(format!("must be {hi} or less"));
    }
    Ok(())
}

fn list(v: &Value) -> Result<&Vec<Value>, String> {
    v.as_array().ok_or_else(|| "must be a list".to_owned())
}

fn color(v: &Value) -> Result<(), String> {
    match v {
        Value::String(s) if hex(s).is_some() && s.starts_with('#') => Ok(()),
        Value::Number(n) if n.as_f64().is_some_and(|x| (0.0..=1.0).contains(&x)) => Ok(()),
        _ => Err("must be #rrggbb or a position 0 to 1 in the palette".to_owned()),
    }
}

fn event(v: &Value) -> Result<(), String> {
    match v {
        Value::String(s) if !s.is_empty() => Ok(()),
        Value::Array(xs) => xs.iter().try_for_each(|e| {
            let ok = e.as_array().is_some_and(|p| {
                (1..=2).contains(&p.len())
                    && p.iter().all(|x| x.as_f64().is_some_and(f64::is_finite))
            });
            if ok {
                Ok(())
            } else {
                Err("must hold [t, strength] pairs".to_owned())
            }
        }),
        Value::Object(o) => {
            if o.keys().any(|k| k != "words" && k != "add") {
                return Err("takes words and add alone".to_owned());
            }
            if o.get("words").is_some_and(|w| !w.is_string()) {
                return Err("words must be text".to_owned());
            }
            match o.get("add") {
                None => Ok(()),
                Some(a) => list(a)?.iter().try_for_each(|p| {
                    numbers::<2>(p)
                        .map(|_| ())
                        .ok_or_else(|| "add must hold [t0, end] pairs".to_owned())
                }),
            }
        }
        _ => Err("must be an event kind, [[t, strength], ...] or { words, add }".to_owned()),
    }
}

/// The `N` finite numbers of a JSON list of exactly `N` items.
pub(crate) fn numbers<const N: usize>(v: &Value) -> Option<[f64; N]> {
    let xs = v.as_array()?;
    if xs.len() != N {
        return None;
    }
    let mut out = [0.0; N];
    for (o, x) in out.iter_mut().zip(xs) {
        *o = x.as_f64().filter(|f| f.is_finite())?;
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use crate::stage::fx::manifest::{ParamSpec, ParamType};

    #[test]
    fn numbers_stay_in_range() {
        let p = ParamSpec::number("low", 0.2).range(0.0, 1.0);
        assert!(p.check(&json!(0.5)).is_ok());
        assert!(p.check(&json!(1.5)).is_err());
        assert!(p.check(&json!("x")).is_err());
        let i = ParamSpec::integer("n", 3).range(1.0, 8.0);
        assert!(i.check(&json!(4)).is_ok());
        assert!(i.check(&json!(4.5)).is_err());
    }

    #[test]
    fn each_type_takes_its_values() {
        let ok = [
            (ParamType::Color, json!("#00c2b8")),
            (ParamType::Color, json!(0.4)),
            (ParamType::Colors, json!(["#000000", 1])),
            (ParamType::Band, json!("voice")),
            (ParamType::Event, json!("kick")),
            (ParamType::Event, json!([[1.5, 0.8], [2.0]])),
            (
                ParamType::Event,
                json!({ "words": "wow|yeah", "add": [[3, 3.4]] }),
            ),
            (ParamType::Times, json!([[1, 2]])),
            (ParamType::Light, json!("cycle")),
            (ParamType::Light, json!([1, 2, 0])),
            (ParamType::Vector, json!([0, 0, 1])),
            (ParamType::Text, json!("")),
            (ParamType::Json, json!({ "any": [1] })),
        ];
        for (ty, v) in ok {
            assert!(ParamSpec::new("k", ty, 0).check(&v).is_ok(), "{ty:?} {v}");
        }
        let bad = [
            (ParamType::Color, json!("00c2b8")),
            (ParamType::Color, json!(2)),
            (ParamType::Band, json!("treble")),
            (ParamType::Event, json!({ "word": "x" })),
            (ParamType::Times, json!([[2, 1]])),
            (ParamType::Vector, json!([0, 1])),
            (ParamType::Bool, json!(1)),
            (ParamType::Text, json!(1)),
            (ParamType::Band, json!(null)),
        ];
        for (ty, v) in bad {
            assert!(ParamSpec::new("k", ty, 0).check(&v).is_err(), "{ty:?} {v}");
        }
    }

    #[test]
    fn an_optional_param_takes_null() {
        let p = ParamSpec::new("on", ParamType::Event, json!(null)).optional();
        assert!(p.check(&json!(null)).is_ok());
        assert!(p.check(&json!("kick")).is_ok());
        assert!(ParamSpec::number("x", 1.0).check(&json!(null)).is_err());
    }
}
