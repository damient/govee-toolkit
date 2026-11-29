//! The check of the parameters of a layer against the manifest of its effect.

use govee_toolkit_stage_fx::EffectManifest;
use serde_json::{Map, Value};

/// Checks the parameters of a layer and fills the defaults of the manifest.
///
/// # Errors
///
/// A sentence for a key that the manifest does not declare, or for a value
/// that fails its check.
pub fn resolve_params(
    effect: &EffectManifest,
    params: &Map<String, Value>,
) -> Result<Map<String, Value>, String> {
    if let Some(key) = params
        .keys()
        .find(|k| !effect.params.iter().any(|p| &p.key == *k))
    {
        return Err(format!("{} declares no parameter {key}", effect.id));
    }
    let mut out = Map::new();
    for spec in &effect.params {
        let v = params.get(&spec.key).unwrap_or(&spec.default);
        spec.check(v)
            .map_err(|why| format!("{}: {why}", spec.key))?;
        out.insert(spec.key.clone(), v.clone());
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use govee_toolkit_stage_fx::{Band, EffectManifest, ParamSpec};
    use serde_json::json;

    use super::resolve_params;

    fn fx() -> EffectManifest {
        EffectManifest::new("flame", "Flame")
            .param(ParamSpec::band("by", Band::Bass))
            .param(ParamSpec::number("low", 0.2).range(0.0, 1.0))
    }

    fn map(v: &serde_json::Value) -> serde_json::Map<String, serde_json::Value> {
        v.as_object().cloned().unwrap_or_default()
    }

    #[test]
    fn fills_the_defaults() {
        let out = resolve_params(&fx(), &map(&json!({ "low": 0.5 })));
        assert_eq!(out, Ok(map(&json!({ "by": "bass", "low": 0.5 }))));
    }

    #[test]
    fn refuses_an_unknown_key_and_a_value_out_of_range() {
        assert!(resolve_params(&fx(), &map(&json!({ "high": 1 }))).is_err());
        assert!(resolve_params(&fx(), &map(&json!({ "low": 2 }))).is_err());
    }
}
