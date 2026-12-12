//! Check the capture on a real machine. It prints the permissions, the
//! devices, then five seconds of frames or analyses.
//!
//! ```sh
//! cargo run -p govee-capture --example probe -- screen
//! cargo run -p govee-capture --example probe -- output
//! cargo run -p govee-capture --example probe -- input
//! ```
//!
//! On macOS, run it in a terminal that holds the permission: Screen
//! Recording for `screen` and `output`, Microphone for `input`.
#![allow(clippy::print_stdout, clippy::print_stderr)]

use std::thread;
use std::time::{Duration, Instant};

use govee_capture::{
    AudioCapture, AudioSource, ScreenCapture, ScreenOptions, displays, inputs, microphone_access,
    outputs, screen_access, system_audio_access,
};

const RUN: Duration = Duration::from_secs(5);

fn main() {
    let what = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "screen".to_owned());
    println!(
        "access: screen {:?}, microphone {:?}, system audio {:?}",
        screen_access(),
        microphone_access(),
        system_audio_access()
    );
    let result = match what.as_str() {
        "screen" => screen(),
        "output" => audio(AudioSource::Output(None)),
        "input" => audio(AudioSource::Input(None)),
        other => Err(format!("unknown mode {other}: use screen, output or input")),
    };
    if let Err(error) = result {
        eprintln!("error: {error}");
        std::process::exit(1);
    }
}

fn screen() -> Result<(), String> {
    for display in displays().map_err(|e| format!("{:?}: {e}", e.kind))? {
        println!("display {display:?}");
    }
    let capture = ScreenCapture::start(ScreenOptions {
        display: None,
        width: 128,
        fps: 30,
    })
    .map_err(|e| format!("{:?}: {e}", e.kind))?;
    let started = Instant::now();
    let mut seen = 0;
    while started.elapsed() < RUN {
        thread::sleep(Duration::from_millis(250));
        if let Some(error) = capture.fault() {
            return Err(format!("{:?}: {error}", error.kind));
        }
        let Some(frame) = capture.latest() else {
            println!("no frame yet");
            continue;
        };
        let image = &frame.image;
        let pixels = image.rgb.as_chunks::<3>().0;
        let mut sum = [0u64; 3];
        for pixel in pixels {
            for (total, channel) in sum.iter_mut().zip(pixel) {
                *total += u64::from(*channel);
            }
        }
        let count = pixels.len().max(1) as u64;
        println!(
            "seq {} ({} new), {} x {}, mean color {:?}",
            frame.seq,
            frame.seq - seen,
            image.width,
            image.height,
            sum.map(|c| c / count)
        );
        seen = frame.seq;
    }
    Ok(())
}

fn audio(source: AudioSource) -> Result<(), String> {
    let list = match source {
        AudioSource::Output(_) => outputs(),
        AudioSource::Input(_) => inputs(),
    };
    for device in list.map_err(|e| format!("{:?}: {e}", e.kind))? {
        println!("device {device:?}");
    }
    let capture = AudioCapture::start(source).map_err(|e| format!("{:?}: {e}", e.kind))?;
    let started = Instant::now();
    while started.elapsed() < RUN {
        thread::sleep(Duration::from_millis(100));
        if let Some(error) = capture.fault() {
            return Err(format!("{:?}: {error}", error.kind));
        }
        let analysis = capture.latest();
        let bars: String = analysis
            .bands
            .iter()
            .map(|&band| match band {
                b if b > 0.75 => '#',
                b if b > 0.5 => '+',
                b if b > 0.25 => '-',
                _ => ' ',
            })
            .collect();
        println!(
            "seq {:5} level {:.2} energy {:.1} beats {:3} |{bars}|",
            analysis.seq, analysis.level, analysis.energy, analysis.beats
        );
    }
    Ok(())
}
