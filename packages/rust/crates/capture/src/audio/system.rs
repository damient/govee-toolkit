//! The mix of the system on macOS, through `ScreenCaptureKit` (macOS 13 and
//! later). It needs the Screen Recording permission.

use std::any::Any;
use std::sync::Arc;

use screencapturekit::prelude::{
    CMSampleBuffer, CMTime, SCContentFilter, SCError, SCStream, SCStreamConfiguration,
    SCStreamDelegateTrait, SCStreamOutputTrait, SCStreamOutputType,
};

use super::Shared;
use crate::screen::macos::{Running, convert, shareable};
use crate::{CaptureError, ErrorKind, Result};

/// The ID of the one entry of [`super::outputs`].
pub(super) const ID: &str = "system";
const RATE: u32 = 48_000;

pub(super) fn open(id: Option<&str>, shared: &Arc<Shared>) -> Result<Box<dyn Any>> {
    if let Some(id) = id.filter(|&id| id != ID) {
        return Err(CaptureError::new(
            ErrorKind::NoDevice,
            format!("macOS captures the mix of the system only, not the output {id}"),
        ));
    }
    let display = shareable()?
        .into_iter()
        .next()
        .ok_or_else(|| CaptureError::new(ErrorKind::NoDevice, "macOS lists no display"))?;
    let filter = SCContentFilter::create()
        .with_display(&display)
        .with_excluding_windows(&[])
        .build()
        .map_err(convert)?;
    // The stream also captures the screen, which no handler reads: keep it
    // as small and as slow as possible.
    let config = SCStreamConfiguration::new()
        .with_width(2)
        .with_height(2)
        .with_minimum_frame_interval(&CMTime::from_seconds(1.0, 1))
        .with_captures_audio(true)
        .with_sample_rate(i32::try_from(RATE).unwrap_or(48_000))
        .with_channel_count(2);
    let mut stream = SCStream::new_with_delegate(&filter, &config, Watch(Arc::clone(shared)))
        .map_err(convert)?;
    stream
        .add_output_handler(Samples(Arc::clone(shared)), SCStreamOutputType::Audio)
        .map_err(convert)?;
    stream.start_capture().map_err(convert)?;
    Ok(Box::new(Running(stream)))
}

struct Watch(Arc<Shared>);

impl SCStreamDelegateTrait for Watch {
    fn did_stop_with_error(&self, error: SCError) {
        self.0.fail(convert(error));
    }
}

struct Samples(Arc<Shared>);

impl SCStreamOutputTrait for Samples {
    fn did_output_sample_buffer(&self, sample: CMSampleBuffer, of_type: SCStreamOutputType) {
        if of_type != SCStreamOutputType::Audio {
            return;
        }
        let Ok(list) = sample.audio_buffer_list() else {
            return;
        };
        // 32-bit float samples. One buffer per channel, or one buffer that
        // interleaves the channels.
        let buffers: Vec<(usize, Vec<f32>)> = (&list)
            .into_iter()
            .map(|buffer| {
                let channels = usize::try_from(buffer.number_channels).unwrap_or(1);
                (channels, floats(buffer.data()))
            })
            .collect();
        match buffers.as_slice() {
            [(channels, samples)] => self.0.push(samples, *channels, RATE),
            [] => {}
            planes => {
                let frames = planes.iter().map(|(_, s)| s.len()).min().unwrap_or(0);
                #[allow(clippy::cast_precision_loss)]
                let scale = 1.0 / planes.len() as f32;
                let mono: Vec<f32> = (0..frames)
                    .map(|i| planes.iter().filter_map(|(_, s)| s.get(i)).sum::<f32>() * scale)
                    .collect();
                self.0.push(&mono, 1, RATE);
            }
        }
    }
}

fn floats(bytes: &[u8]) -> Vec<f32> {
    bytes
        .as_chunks::<4>()
        .0
        .iter()
        .map(|b| f32::from_ne_bytes(*b))
        .collect()
}
