//! Decodes a track to samples, with decoders under a permissive license:
//! `hound` (wav), `claxon` (flac), `lewton` (ogg) and `minimp3` (mp3).

use std::fs::File;
use std::io::BufReader;
use std::path::Path;
use std::sync::Arc;

use super::audio::Pcm;

#[allow(clippy::cast_precision_loss)]
fn scale(sample: i32, bits: u32) -> f32 {
    let full = (1_u64 << bits.clamp(1, 32).saturating_sub(1)) as f32;
    sample as f32 / full
}

fn open(path: &Path) -> Result<BufReader<File>, String> {
    File::open(path)
        .map(BufReader::new)
        .map_err(|e| e.to_string())
}

fn wav(path: &Path) -> Result<Pcm, String> {
    let reader = hound::WavReader::new(open(path)?).map_err(|e| e.to_string())?;
    let spec = reader.spec();
    let samples: Result<Vec<f32>, _> = match spec.sample_format {
        hound::SampleFormat::Float => reader.into_samples::<f32>().collect(),
        hound::SampleFormat::Int => {
            let bits = u32::from(spec.bits_per_sample);
            reader
                .into_samples::<i32>()
                .map(|s| s.map(|s| scale(s, bits)))
                .collect()
        }
    };
    Ok(Pcm {
        channels: spec.channels,
        rate: spec.sample_rate,
        samples: Arc::from(samples.map_err(|e| e.to_string())?),
    })
}

fn flac(path: &Path) -> Result<Pcm, String> {
    let mut reader = claxon::FlacReader::new(open(path)?).map_err(|e| e.to_string())?;
    let info = reader.streaminfo();
    let samples: Result<Vec<f32>, _> = reader
        .samples()
        .map(|s| s.map(|s| scale(s, info.bits_per_sample)))
        .collect();
    Ok(Pcm {
        channels: u16::try_from(info.channels).map_err(|e| e.to_string())?,
        rate: info.sample_rate,
        samples: Arc::from(samples.map_err(|e| e.to_string())?),
    })
}

fn ogg(path: &Path) -> Result<Pcm, String> {
    let mut reader =
        lewton::inside_ogg::OggStreamReader::new(open(path)?).map_err(|e| e.to_string())?;
    let mut samples = Vec::new();
    while let Some(packet) = reader.read_dec_packet_itl().map_err(|e| e.to_string())? {
        samples.extend(packet.into_iter().map(|s| scale(i32::from(s), 16)));
    }
    Ok(Pcm {
        channels: u16::from(reader.ident_hdr.audio_channels),
        rate: reader.ident_hdr.audio_sample_rate,
        samples: Arc::from(samples),
    })
}

fn mp3(path: &Path) -> Result<Pcm, String> {
    let mut decoder = minimp3::Decoder::new(open(path)?);
    let (mut channels, mut rate, mut samples) = (0, 0, Vec::new());
    loop {
        match decoder.next_frame() {
            Ok(frame) => {
                channels = frame.channels;
                rate = frame.sample_rate;
                samples.extend(frame.data.into_iter().map(|s| scale(i32::from(s), 16)));
            }
            Err(minimp3::Error::Eof) => break,
            Err(minimp3::Error::SkippedData) => {}
            Err(error) => return Err(error.to_string()),
        }
    }
    if samples.is_empty() {
        return Err("the file holds no MP3 audio".to_owned());
    }
    Ok(Pcm {
        channels: u16::try_from(channels).map_err(|e| e.to_string())?,
        rate: u32::try_from(rate).map_err(|e| e.to_string())?,
        samples: Arc::from(samples),
    })
}

/// Decodes the whole file. A format of `track.json` that this build does
/// not decode, such as `m4a`, is an error.
pub(crate) fn decode(path: &Path) -> Result<Pcm, String> {
    let extension = path.extension().and_then(|e| e.to_str()).unwrap_or("");
    let pcm = match extension {
        "wav" => wav(path),
        "flac" => flac(path),
        "ogg" => ogg(path),
        "mp3" => mp3(path),
        other => Err(format!("this server does not play `.{other}` audio")),
    }
    .map_err(|e| format!("the audio does not decode: {e}"))?;
    if pcm.channels == 0 || pcm.rate == 0 {
        return Err("the audio has no channel or no sample rate".to_owned());
    }
    Ok(pcm)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    #[test]
    fn a_wav_decodes_to_its_samples() {
        let dir = std::env::temp_dir().join(format!("govee-decode-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("audio.wav");
        let spec = hound::WavSpec {
            channels: 2,
            sample_rate: 8000,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        };
        let mut writer = hound::WavWriter::create(&path, spec).unwrap();
        for _ in 0..8000 {
            writer.write_sample(16384_i16).unwrap();
            writer.write_sample(-16384_i16).unwrap();
        }
        writer.finalize().unwrap();
        let pcm = decode(&path).unwrap();
        assert_eq!((pcm.channels, pcm.rate), (2, 8000));
        assert!((pcm.duration() - 1.0).abs() < 1e-9);
        assert!((pcm.samples.first().copied().unwrap() - 0.5).abs() < 1e-6);
        assert!(decode(&dir.join("audio.m4a")).is_err());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
