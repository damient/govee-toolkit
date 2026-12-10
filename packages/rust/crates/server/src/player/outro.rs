//! The end of a scene without a blackout: each light goes back to its look
//! before the scene over the transition, then takes back its state.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use govee_toolkit::stream::SegmentStream;
use govee_toolkit::{DeviceId, Govee, Verb};
use tokio::time::Instant;

use super::deliver::send;
use super::engine::Fault;
use super::lights::BULB_GAP;
use super::start::Before;

/// The time between two frames of a stream.
const FRAME: Duration = Duration::from_millis(33);

/// The brightness command needs this time to land before the close.
const HOLD: Duration = Duration::from_millis(200);

#[derive(Debug)]
pub(super) struct Outro {
    pub(super) device: DeviceId,
    /// `None` for a bulb.
    pub(super) stream: Option<Arc<SegmentStream>>,
    pub(super) before: Before,
    /// The colors that the light received last.
    pub(super) last: Vec<[u8; 3]>,
    /// The verbs that put the light back.
    pub(super) verbs: Vec<Verb>,
    pub(super) time: Duration,
}

/// A stream that fails stops the mix: the light takes back its state at once.
pub(super) async fn play(govee: Arc<Govee>, outro: Outro, faults: Arc<Mutex<Vec<Fault>>>) {
    let Outro {
        device,
        stream,
        before,
        last,
        verbs,
        time,
    } = outro;
    let start = Instant::now();
    let step = if stream.is_some() {
        FRAME
    } else {
        Duration::from_secs_f64(BULB_GAP)
    };
    loop {
        let f = start.elapsed().as_secs_f64() / time.as_secs_f64();
        if f >= 1.0 {
            break;
        }
        // The light runs at the brightness of the scene until the end.
        let colors = before.mix(&last, 1.0 - f, true);
        match &stream {
            Some(stream) if stream.set_all(&colors).is_err() => break,
            Some(_) => {}
            None => {
                let color = colors.first().copied().unwrap_or_default();
                send(&govee, &device, &faults, vec![Verb::Color(color)], None).await;
            }
        }
        tokio::time::sleep(step).await;
    }
    let Some(stream) = stream else {
        return send(&govee, &device, &faults, verbs, None).await;
    };
    // An armed channel keeps a brightness command. The look before then
    // goes at its own brightness, and the close gives back the color.
    let _ = stream.set_all(&before.mix(&last, 0.0, true));
    send(&govee, &device, &faults, verbs, None).await;
    let _ = stream.set_all(&before.mix(&last, 0.0, false));
    tokio::time::sleep(HOLD).await;
    let _ = stream.close().await;
}
