//! Renders a scene of Stage offline, with no socket and no audio.
//!
//! ```text
//! cargo run -p govee-toolkit-server --no-default-features --example stage-render -- \
//!   --scene scene.json --music music.json --pixels pixels.json --effects <folder> \
//!   --from 30 --to 40 --fps 30 > frames.rgb
//! ```
//!
//! `--pixels` takes the body of `GET /stages/{room}/pixels`, or a bare list of
//! its records. The consecutive pixels of one device are one light. `--effects`
//! loads each `.luau` file of the folder.
//!
//! The output is raw: for each frame, 3 bytes per pixel, in the order of
//! `--pixels`. The frames are at `from + i / fps` for each such time before
//! `to`. The faults of the engine go to the standard error as one JSON
//! record, `{ "faults": [...] }`, and a failure as an error record.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;

use clap::Parser;
use govee_toolkit::exit::{Failure, Writer};
use govee_toolkit_server::stage::fx::{Bounds, Kind, Pixel};
use govee_toolkit_server::stage::{
    EffectHost, Engine, LightPixels, Modules, Music, Problem, RoomPixels, Scene,
};
use serde::Deserialize;
use serde_json::json;

#[derive(Parser)]
struct Args {
    /// The scene file.
    #[arg(long)]
    scene: PathBuf,
    /// `music.json`.
    #[arg(long)]
    music: PathBuf,
    /// The pixel records of the room.
    #[arg(long)]
    pixels: PathBuf,
    /// A folder of `.luau` effect modules.
    #[arg(long)]
    effects: PathBuf,
    /// The time of the first frame, in seconds of the music.
    #[arg(long, default_value_t = 0.0)]
    from: f64,
    /// The time after the last frame, in seconds of the music.
    #[arg(long)]
    to: f64,
    /// Frames per second.
    #[arg(long, default_value_t = 30.0)]
    fps: f64,
}

/// One pixel record of `GET /stages/{room}/pixels`.
#[derive(Deserialize)]
struct Record {
    pos: [f32; 3],
    u: f32,
    h: f32,
    angle: f32,
    ring: u32,
    col: u32,
    kind: Kind,
    light: String,
    seed: u32,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Records {
    Body { pixels: Vec<Record> },
    List(Vec<Record>),
}

fn read(path: &Path) -> Result<Vec<u8>, Failure> {
    std::fs::read(path).map_err(|e| Failure::config(format!("{}: {e}", path.display())))
}

fn json<T: for<'de> Deserialize<'de>>(path: &Path) -> Result<T, Failure> {
    serde_json::from_slice(&read(path)?)
        .map_err(|e| Failure::config(format!("{}: {e}", path.display())))
}

fn room(records: Vec<Record>) -> RoomPixels {
    let mut room = RoomPixels::default();
    let mut lo = [f32::INFINITY; 3];
    let mut hi = [f32::NEG_INFINITY; 3];
    for r in records {
        for ((l, h), x) in lo.iter_mut().zip(&mut hi).zip(r.pos) {
            *l = l.min(x);
            *h = h.max(x);
        }
        if room.lights.last().is_none_or(|l| l.device != r.light) {
            room.lights.push(LightPixels {
                device: r.light.clone(),
                kind: r.kind,
                pixels: Vec::new(),
            });
        }
        let light = u32::try_from(room.lights.len() - 1).unwrap_or(u32::MAX);
        if let Some(l) = room.lights.last_mut() {
            l.pixels.push(Pixel {
                pos: r.pos,
                u: r.u,
                h: r.h,
                angle: r.angle,
                ring: r.ring,
                col: r.col,
                kind: r.kind,
                light,
                seed: r.seed,
            });
        }
    }
    if !room.lights.is_empty() {
        let mut center = [0.0; 3];
        for ((c, l), h) in center.iter_mut().zip(lo).zip(hi) {
            *c = l.midpoint(h);
        }
        room.bounds = Bounds { lo, hi, center };
    }
    room
}

fn modules(folder: &Path) -> Result<Modules, Failure> {
    let host = EffectHost::default();
    let mut modules = Modules::new();
    let fail = |path: &Path, e: &dyn std::fmt::Display| {
        Failure::config(format!("{}: {e}", path.display()))
    };
    let entries = std::fs::read_dir(folder).map_err(|e| fail(folder, &e))?;
    for entry in entries {
        let path = entry.map_err(|e| fail(folder, &e))?.path();
        if path.extension().is_some_and(|x| x == "luau") {
            let module = host.load(&read(&path)?).map_err(|e| fail(&path, &e))?;
            modules.insert(module);
        }
    }
    Ok(modules)
}

fn run(args: &Args, writer: Writer) -> Result<(), Failure> {
    if args.fps.is_nan() || args.fps <= 0.0 {
        return Err(Failure::usage("--fps must be above 0"));
    }
    let problem = |path: &Path, p: Problem| {
        Failure::config(format!("{}: {}: {}", path.display(), p.path, p.message))
    };
    let scene: Scene = json(&args.scene)?;
    scene.check().map_err(|p| problem(&args.scene, p))?;
    let music = Music::new(json(&args.music)?).map_err(|p| problem(&args.music, p))?;
    let records = match json::<Records>(&args.pixels)? {
        Records::Body { pixels } | Records::List(pixels) => pixels,
    };
    let room = room(records);
    let modules = modules(&args.effects)?;
    let mut engine = Engine::new(scene, &room, Arc::new(music), &modules);
    let broken = |e: std::io::Error| Failure::internal(format!("standard output: {e}"));
    let mut out = std::io::BufWriter::new(std::io::stdout().lock());
    let mut i = 0u32;
    loop {
        let t = args.from + f64::from(i) / args.fps;
        if t >= args.to {
            break;
        }
        out.write_all(engine.render(t).rgb()).map_err(broken)?;
        i += 1;
    }
    out.flush().map_err(broken)?;
    let faults = engine.faults();
    if !faults.is_empty() {
        let text = faults
            .iter()
            .map(|f| format!("{} ({}): {}", f.layer, f.effect, f.message))
            .collect::<Vec<_>>()
            .join("\n");
        writer.warn(&json!({ "faults": faults }), &text);
    }
    Ok(())
}

fn main() -> ExitCode {
    let writer = Writer::new(true);
    match run(&Args::parse(), writer) {
        Ok(()) => ExitCode::SUCCESS,
        Err(failure) => writer.failure(&failure),
    }
}
