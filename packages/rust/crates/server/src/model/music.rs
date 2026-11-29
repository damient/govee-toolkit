use serde_json::Value;

/// Checks the required keys of `music.json` and answers `duration`.
pub(crate) fn check_music(bytes: &[u8]) -> Result<f64, String> {
    let music: Value =
        serde_json::from_slice(bytes).map_err(|e| format!("`music.json` is not JSON: {e}"))?;
    if music.get("version").and_then(Value::as_u64) != Some(1) {
        return Err("`music.json` must have `\"version\": 1`".to_owned());
    }
    let positive = |key: &str| {
        music
            .get(key)
            .and_then(Value::as_f64)
            .filter(|v| v.is_finite() && *v > 0.0)
            .ok_or_else(|| format!("`music.json` must have `{key}`, a number above 0"))
    };
    let duration = positive("duration")?;
    positive("fps")?;
    positive("tempo")?;
    for key in ["beats", "downbeats"] {
        if !music.get(key).is_some_and(Value::is_array) {
            return Err(format!("`music.json` must have `{key}`, a list of times"));
        }
    }
    if !music.pointer("/series/rms").is_some_and(Value::is_array) {
        return Err("`music.json` must have `series.rms`, a list of values".to_owned());
    }
    Ok(duration)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn music_needs_its_required_keys() {
        let good = json!({ "version": 1, "duration": 10.5, "fps": 50, "tempo": 120,
            "beats": [], "downbeats": [], "series": { "rms": [] } });
        assert_eq!(check_music(good.to_string().as_bytes()), Ok(10.5));
        for key in ["duration", "beats", "series"] {
            let mut bad = good.clone();
            bad.as_object_mut().map(|m| m.remove(key));
            assert!(check_music(bad.to_string().as_bytes()).is_err(), "{key}");
        }
        assert!(check_music(b"{").is_err());
    }
}
