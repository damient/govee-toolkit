//! Decodes a track to samples with `symphonia`, through `rodio`: mp3, wav,
//! flac, ogg and m4a.

use std::fs::File;
use std::path::Path;
use std::sync::Arc;

use rodio::{Decoder, Source};

use super::audio::Pcm;

fn fail(e: &dyn std::fmt::Display) -> String {
    format!("the audio does not decode: {e}")
}

/// A format that the extension does not name gets the probe of every
/// decoder.
fn decoder(path: &Path) -> Result<Decoder<std::io::BufReader<File>>, String> {
    let file = File::open(path).map_err(|e| fail(&e))?;
    let length = file.metadata().map_err(|e| fail(&e))?.len();
    let mut builder = Decoder::builder()
        .with_data(std::io::BufReader::new(file))
        .with_byte_len(length)
        .with_seekable(true);
    if let Some(extension) = path.extension().and_then(|e| e.to_str()) {
        builder = builder.with_hint(extension);
    }
    builder.build().map_err(|e| fail(&e))
}

/// Decodes the whole file.
pub(crate) fn decode(path: &Path) -> Result<Pcm, String> {
    let decoder = decoder(path)?;
    let channels = decoder.channels().get();
    let rate = decoder.sample_rate().get();
    let samples: Vec<f32> = decoder.collect();
    if samples.is_empty() {
        return Err("the audio holds no sample".to_owned());
    }
    Ok(Pcm {
        channels,
        rate,
        samples: Arc::from(samples),
    })
}

/// In seconds. The header of the file gives it, or else a full decode.
pub(crate) fn duration(path: &Path) -> Result<f64, String> {
    match decoder(path)?.total_duration() {
        Some(duration) if !duration.is_zero() => Ok(duration.as_secs_f64()),
        _ => decode(path).map(|pcm| pcm.duration()),
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    /// A WAV file of 16-bit samples.
    fn wav(channels: u16, rate: u32, samples: &[i16]) -> Vec<u8> {
        let data = u32::try_from(samples.len() * 2).unwrap();
        let mut out = Vec::new();
        out.extend_from_slice(b"RIFF");
        out.extend_from_slice(&(36 + data).to_le_bytes());
        out.extend_from_slice(b"WAVEfmt ");
        out.extend_from_slice(&16_u32.to_le_bytes());
        out.extend_from_slice(&1_u16.to_le_bytes());
        out.extend_from_slice(&channels.to_le_bytes());
        out.extend_from_slice(&rate.to_le_bytes());
        out.extend_from_slice(&(rate * u32::from(channels) * 2).to_le_bytes());
        out.extend_from_slice(&(channels * 2).to_le_bytes());
        out.extend_from_slice(&16_u16.to_le_bytes());
        out.extend_from_slice(b"data");
        out.extend_from_slice(&data.to_le_bytes());
        for sample in samples {
            out.extend_from_slice(&sample.to_le_bytes());
        }
        out
    }

    #[test]
    fn a_wav_decodes_to_its_samples() {
        let dir = std::env::temp_dir().join(format!("govee-decode-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("audio.wav");
        let samples: Vec<i16> = (0..8000).flat_map(|_| [16384, -16384]).collect();
        std::fs::write(&path, wav(2, 8000, &samples)).unwrap();
        let pcm = decode(&path).unwrap();
        assert_eq!((pcm.channels, pcm.rate), (2, 8000));
        assert!((pcm.duration() - 1.0).abs() < 1e-3);
        assert!((pcm.samples.first().copied().unwrap() - 0.5).abs() < 1e-3);
        assert!((duration(&path).unwrap() - 1.0).abs() < 1e-3);
        std::fs::write(dir.join("noise.m4a"), b"not audio").unwrap();
        assert!(decode(&dir.join("noise.m4a")).is_err());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
