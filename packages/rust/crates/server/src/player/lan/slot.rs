//! The state of one plan: what its opening and the frames share, and what
//! the frames keep.

use std::sync::Arc;
use std::time::Duration;

use govee_toolkit::stream::SegmentStream;
use tokio::time::Instant;

use crate::player::lights::Pacer;
use crate::player::start::Before;

/// Where a light starts the scene from.
#[derive(Debug, Clone, Default)]
pub(super) enum Intro {
    /// The status of the light is not read yet. A bulb waits for it.
    #[default]
    Unread,
    /// The scene mixes in from [`Slot::look`].
    Look,
    Scene,
}

/// What the opening of one plan and the frames share.
#[derive(Debug, Default)]
pub(super) struct Slot {
    /// `Some` while the stream is open.
    pub(super) stream: Option<Arc<SegmentStream>>,
    pub(super) intro: Intro,
    /// The look before the scene, for the mix in and for the end.
    pub(super) look: Option<Before>,
}

/// What the frames keep for one plan.
#[derive(Debug, Default)]
pub(super) struct Light {
    pub(super) pacer: Pacer,
    /// The brightness waits for the first frame. Sent before it, the
    /// brightness lights the previous look of the light for an instant.
    pub(super) dim: bool,
    /// The time of the first frame.
    pub(super) since: Option<Instant>,
    /// The colors that the light received last.
    pub(super) last: Vec<[u8; 3]>,
}

impl Light {
    /// Ready for a new opening: the pacer keeps its beat.
    pub(super) fn reset(&mut self, dim: bool) {
        self.dim = dim;
        self.since = None;
        self.last.clear();
    }
}

/// The colors to send to the light: the scene, or the look before it mixed
/// into the scene. `None`: wait. During the mix, also the share of the scene
/// and the brightness before it.
pub(super) fn colors(
    slot: &mut Slot,
    light: &mut Light,
    transition: Duration,
    scene: Vec<[u8; 3]>,
) -> Option<(Vec<[u8; 3]>, Option<Mix>)> {
    if matches!(slot.intro, Intro::Unread) {
        return None;
    }
    let since = *light.since.get_or_insert_with(Instant::now);
    let (Intro::Look, Some(before)) = (&slot.intro, &slot.look) else {
        return Some((scene, None));
    };
    let f = since.elapsed().as_secs_f64() / transition.as_secs_f64();
    if f >= 1.0 {
        slot.intro = Intro::Scene;
        return Some((scene, None));
    }
    // The brightness ramps beside the colors, so the colors stay as they
    // are: a scale by the brightness flashes when the two do not land
    // together.
    let mix = Mix {
        f,
        from: before.brightness(),
        left: transition.saturating_sub(since.elapsed()),
    };
    Some((before.mix(&scene, f, false), Some(mix)))
}

/// A light during its mix into the scene.
#[derive(Debug, Clone, Copy)]
pub(super) struct Mix {
    /// The share of the scene, 0 to 1.
    pub(super) f: f64,
    /// The brightness before the scene.
    pub(super) from: Option<i64>,
    /// The time to the end of the mix.
    pub(super) left: Duration,
}
