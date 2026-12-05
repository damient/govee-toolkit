//! What the server last sent to each light: a drawing, a scene or a music
//! effect. The light
//! answers no read of either, so a client that opens later reads it here.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

use govee_toolkit::DeviceId;
use serde_json::{Value, json};

use crate::studio::Hex;

#[derive(Debug, Clone)]
pub(crate) enum Look {
    Drawing(Arc<[Hex]>),
    /// The name or the code of the request, as the client sent it, and the
    /// `hue` of the request, 0 when it had none.
    Scene(String, u16),
    /// The code of the effect.
    Music(i64),
}

impl Look {
    /// `null` when the look is not a drawing.
    pub(crate) fn drawing(look: Option<&Self>) -> Value {
        match look {
            Some(Self::Drawing(colors)) => json!(&colors[..]),
            _ => Value::Null,
        }
    }

    /// `null` when the look is not a scene.
    pub(crate) fn scene(look: Option<&Self>) -> Value {
        match look {
            Some(Self::Scene(scene, _)) => json!(scene),
            _ => Value::Null,
        }
    }

    /// The `hue` of the scene, `null` when the look is not a scene.
    pub(crate) fn hue(look: Option<&Self>) -> Value {
        match look {
            Some(Self::Scene(_, hue)) => json!(hue),
            _ => Value::Null,
        }
    }

    /// `null` when the look is not a music effect.
    pub(crate) fn music(look: Option<&Self>) -> Value {
        match look {
            Some(Self::Music(code)) => json!(code),
            _ => Value::Null,
        }
    }
}

/// Lost when the server stops, and stale after another controller changes
/// the light.
#[derive(Debug, Default)]
pub(crate) struct Shown(Mutex<HashMap<DeviceId, Look>>);

impl Shown {
    pub(crate) fn set(&self, id: &DeviceId, look: &Look) {
        self.lock().insert(id.clone(), look.clone());
    }

    pub(crate) fn clear(&self, id: &DeviceId) {
        self.lock().remove(id);
    }

    pub(crate) fn get(&self, id: &DeviceId) -> Option<Look> {
        self.lock().get(id).cloned()
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<DeviceId, Look>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_hue_follows_the_scene_and_nothing_else() {
        let scene = Look::Scene("2867".to_owned(), 120);
        assert_eq!(Look::hue(Some(&scene)), json!(120));
        assert_eq!(Look::scene(Some(&scene)), json!("2867"));
        assert_eq!(Look::hue(Some(&Look::Music(3))), Value::Null);
        assert_eq!(Look::hue(None), Value::Null);
    }
}
