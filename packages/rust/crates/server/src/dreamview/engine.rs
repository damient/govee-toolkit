//! The engine: one task, one frame per tick for every light.

use std::sync::Arc;
use std::time::{Duration, SystemTime};

use futures_util::future::join_all;
use tokio::sync::oneshot;
use tokio::time::{Instant, MissedTickBehavior, interval_at};

use super::color::{BLACK, Content, Rgb, content, saturate, smooth, to_bytes};
use super::commands::COMMAND_HZ;
use super::effects::{self, Look};
use super::rig::{Light, LightState, Rig, Sink};
use super::screen::{Mapper, Target};
use super::settings::{Mode, Settings, SourceKind, Store};
use super::source::{AudioFeed, AudioSource, CaptureError, ScreenFeed, ScreenOptions, Sources};
use super::{Context, Fault, Shared, State};

mod mend;
mod spread;
#[cfg(test)]
mod spread_tests;
use mend::{LIGHT_RETRY, Wait};
pub(crate) use spread::Spread;

/// The frames per second of both modes: the rate of the screen capture and
/// of the ticks. Each frame goes to each stream, unless the device file
/// measured a lower rate for the light.
pub(crate) const FRAME_HZ: u32 = 30;

/// The longest step of time that an effect takes, in seconds.
const DT_MAX: f32 = 0.25;

/// The share of the image that a border edge moves at each new frame.
const BORDER_STEP: f32 = 0.01;

pub(crate) enum Feed {
    Screen(Box<dyn ScreenFeed>),
    Audio(Box<dyn AudioFeed>),
}

/// The width of the screen capture: four pixels per grid column, 160 at least.
pub(crate) fn capture_width(settings: &Settings) -> u32 {
    (settings.screen.grid.cols * 4).clamp(160, 512)
}

fn screen_options(settings: &Settings, fps: u32) -> ScreenOptions {
    ScreenOptions {
        display: settings.screen.display.clone(),
        width: capture_width(settings),
        fps,
    }
}

pub(crate) fn audio_source(settings: &Settings) -> AudioSource {
    let source = &settings.music.source;
    match source.kind {
        SourceKind::Output => AudioSource::Output(source.id.clone()),
        SourceKind::Input => AudioSource::Input(source.id.clone()),
    }
}

/// A capture start can wait for the system: it runs on a blocking thread.
/// `fps` is the rate of a screen capture.
pub(crate) async fn start_feed(
    sources: &Arc<dyn Sources>,
    mode: Mode,
    settings: &Settings,
    fps: u32,
) -> Result<Feed, Fault> {
    let sources = Arc::clone(sources);
    let started = match mode {
        Mode::Screen => {
            let options = screen_options(settings, fps);
            tokio::task::spawn_blocking(move || sources.start_screen(options).map(Feed::Screen))
                .await
        }
        Mode::Music => {
            let source = audio_source(settings);
            tokio::task::spawn_blocking(move || sources.start_audio(source).map(Feed::Audio)).await
        }
    };
    match started {
        Ok(feed) => feed.map_err(Fault::from),
        Err(error) => Err(Fault::new("capture", error.to_string())),
    }
}

/// One light of the run.
pub(crate) struct Out {
    light: Light,
    /// `None` once the stream failed.
    sink: Option<Box<dyn Sink>>,
    /// The colors of the last tick, before the brightness.
    colors: Vec<Rgb>,
    /// The screen mode: the colors of the last frame of the capture, before
    /// the smoothing. Empty: map the frame again.
    raw: Vec<Rgb>,
    fx: effects::State,
    /// The timing of a light that takes `color` commands, for a stream of one
    /// zone in both modes.
    glide: effects::Glide,
    /// Set while the stream is out and the engine tries to open it again.
    wait: Option<Wait>,
}

impl Out {
    pub(crate) fn new(light: Light, sink: Box<dyn Sink>, seed: u64) -> Self {
        Self {
            light,
            sink: Some(sink),
            colors: Vec::new(),
            raw: Vec::new(),
            fx: effects::State::seeded(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15)),
            glide: effects::Glide::default(),
            wait: None,
        }
    }
}

pub(crate) struct Parts {
    pub(crate) feed: Feed,
    pub(crate) outs: Vec<Out>,
    pub(crate) mapper: Mapper,
    /// The room mapping of the music mode. `None`: each light runs the effect.
    pub(crate) spread: Option<Spread>,
    pub(crate) settings: Arc<Settings>,
    pub(crate) store: Arc<Store>,
    pub(crate) context: Arc<Context>,
    pub(crate) sources: Arc<dyn Sources>,
    pub(crate) rig: Arc<dyn Rig>,
    pub(crate) shared: Arc<Shared>,
}

pub(crate) struct Engine {
    parts: Parts,
    look: Look,
    /// The effect of the room mapping of the music mode.
    strip: effects::State,
    content: Option<Content>,
    seq: u64,
    /// Set while the capture is out and the engine tries to start it again.
    lost: Option<Wait>,
    /// The wall clock of the last tick: a jump means a sleep.
    wall: SystemTime,
    lock: bool,
    checked: Instant,
}

impl Engine {
    pub(crate) fn new(parts: Parts) -> Self {
        let look = Look::of(&parts.settings.music, &parts.settings.palette());
        Self {
            parts,
            look,
            strip: effects::State::seeded(0x2545_f491_4f6c_dd1d),
            content: None,
            seq: 0,
            lost: None,
            wall: SystemTime::now(),
            lock: false,
            checked: Instant::now(),
        }
    }

    /// Answers the streams that are still open.
    pub(crate) async fn run(mut self, mut stop: oneshot::Receiver<()>) -> Vec<Box<dyn Sink>> {
        let period = Duration::from_secs_f64(1.0 / f64::from(FRAME_HZ));
        let mut ticker = interval_at(Instant::now(), period);
        ticker.set_missed_tick_behavior(MissedTickBehavior::Skip);
        let mut last = Instant::now();
        loop {
            tokio::select! {
                _ = &mut stop => break,
                _ = ticker.tick() => {}
            }
            let now = Instant::now();
            let wall = SystemTime::now();
            if mend::slept(self.wall, wall) {
                self.resume(now).await;
            }
            self.wall = wall;
            let dt = now.duration_since(last).as_secs_f32().min(DT_MAX);
            last = now;
            let result = match self.mend(now).await {
                Ok(()) => match self.refresh().await {
                    Ok(()) => self.tick(dt),
                    Err(fault) => Err(fault),
                },
                Err(fault) => Err(fault),
            };
            if let Err(fault) = result {
                return self.fail(fault).await;
            }
        }
        self.parts
            .outs
            .into_iter()
            .filter_map(|out| out.sink)
            .collect()
    }

    /// Takes a change of the settings. A change of `mode` or of `lights`
    /// waits for the next start.
    async fn refresh(&mut self) -> Result<(), Fault> {
        let next = self.parts.store.get();
        if Arc::ptr_eq(&next, &self.parts.settings) {
            return Ok(());
        }
        let before = std::mem::replace(&mut self.parts.settings, Arc::clone(&next));
        self.look = Look::of(&next.music, &next.palette());
        match self.parts.feed {
            Feed::Screen(_) => {
                let (old, new) = (&before.screen, &next.screen);
                if screen_options(&before, FRAME_HZ) != screen_options(&next, FRAME_HZ) {
                    self.restart(Mode::Screen).await?;
                }
                if (old.mapping, &old.grid, &before.room) != (new.mapping, &new.grid, &next.room) {
                    let targets = self.targets();
                    self.parts.mapper = self.parts.context.mapper(&next, &targets)?;
                    for out in &mut self.parts.outs {
                        out.raw.clear();
                    }
                }
            }
            Feed::Audio(_) => {
                if audio_source(&before) != audio_source(&next) {
                    self.restart(Mode::Music).await?;
                }
                let (old, new) = (&before.music, &next.music);
                let key = |m: &super::settings::Music, room| {
                    (m.mapping, m.direction, m.effect.by_beat(), room)
                };
                if key(old, &before.room) != key(new, &next.room) {
                    let targets = self.targets();
                    self.parts.spread = self.parts.context.spread(&next, &targets)?;
                }
            }
        }
        Ok(())
    }

    async fn restart(&mut self, mode: Mode) -> Result<(), Fault> {
        self.parts.feed =
            start_feed(&self.parts.sources, mode, &self.parts.settings, FRAME_HZ).await?;
        self.content = None;
        Ok(())
    }

    fn targets(&self) -> Vec<Target> {
        self.parts
            .outs
            .iter()
            .map(|out| Target {
                device: out.light.device.clone(),
                zones: out
                    .sink
                    .as_ref()
                    .map_or_else(|| out.light.zones.unwrap_or(0), |sink| sink.zones()),
            })
            .collect()
    }

    fn tick(&mut self, dt: f32) -> Result<(), Fault> {
        let locked = matches!(self.parts.feed, Feed::Screen(_)) && self.locked();
        let settings = Arc::clone(&self.parts.settings);
        match &self.parts.feed {
            Feed::Screen(feed) => {
                if watch(&mut self.lost, feed.fault())? || locked {
                    self.dark();
                    return Ok(());
                }
                let Some(frame) = feed.latest() else {
                    return Ok(());
                };
                let fresh = self.content.is_none() || frame.seq != self.seq;
                if fresh {
                    self.seq = frame.seq;
                    let target = if settings.screen.black_borders {
                        content(&frame.image)
                    } else {
                        Content::whole(&frame.image)
                    };
                    self.content = Some(self.content.map_or(target, |held| {
                        held.toward(target, &frame.image, BORDER_STEP)
                    }));
                }
                let area = self.content.unwrap_or_else(|| Content::whole(&frame.image));
                #[allow(clippy::cast_possible_truncation)]
                let (amount, keep) = (
                    settings.screen.saturation as f32,
                    settings.screen.smoothing as f32,
                );
                for (index, out) in self.parts.outs.iter_mut().enumerate() {
                    if fresh || out.raw.is_empty() {
                        out.raw = self.parts.mapper.colors(&frame.image, area, index);
                    }
                    out.colors.resize(out.raw.len(), BLACK);
                    for (kept, now) in out.colors.iter_mut().zip(&out.raw) {
                        *kept = smooth(*kept, saturate(*now, amount), keep);
                    }
                }
                self.parts
                    .shared
                    .set_view(|view| view.screen = Some(frame.image));
            }
            Feed::Audio(feed) => {
                if watch(&mut self.lost, feed.fault())? {
                    self.dark();
                    return Ok(());
                }
                let analysis = feed.latest();
                let strip = self.parts.spread.as_mut().map(|spread| {
                    spread.turn(analysis.beats);
                    let zones = spread.zones();
                    effects::render(&self.look, &mut self.strip, &analysis, zones, dt)
                });
                for (index, out) in self.parts.outs.iter_mut().enumerate() {
                    let zones = out.sink.as_ref().map_or(0, |sink| sink.zones());
                    out.colors = match (&self.parts.spread, &strip) {
                        (Some(spread), Some(strip)) => spread.colors(strip, index),
                        _ => effects::render(&self.look, &mut out.fx, &analysis, zones, dt),
                    };
                }
                self.parts
                    .shared
                    .set_view(|view| view.analysis = Some(analysis));
            }
        }
        self.send(&settings, Some(dt));
        Ok(())
    }

    /// `dt` is the time since the last tick. `None` sends the colors as
    /// they are, also to a light of one zone.
    fn send(&mut self, settings: &Settings, dt: Option<f32>) {
        let mut lost = Vec::new();
        let mut shown = Vec::with_capacity(self.parts.outs.len());
        for out in &mut self.parts.outs {
            let Some(sink) = &out.sink else { continue };
            let level = settings.level(&out.light.device);
            // A stream of one zone takes the timing of a light that takes
            // `color` commands, in both modes.
            let bytes: Vec<[u8; 3]> = match (dt, sink.zones(), out.colors.first()) {
                (Some(dt), 1, Some(color)) if sink.rate_hz() > COMMAND_HZ => {
                    vec![to_bytes(out.glide.next(*color, dt), level)]
                }
                _ => out.colors.iter().map(|c| to_bytes(*c, level)).collect(),
            };
            if let Err(error) = sink.send(&bytes) {
                tracing::warn!(device = %out.light.device, %error, "a DreamView stream failed");
                lost.extend(out.sink.take());
                out.light.state = LightState::Unreachable;
                out.light.rate_hz = None;
                out.light.error = Some(error.clone());
                out.wait = Some(Wait::new(
                    Fault::new("stream", error),
                    Instant::now(),
                    LIGHT_RETRY,
                ));
                continue;
            }
            shown.push((out.light.device.clone(), bytes));
        }
        self.parts
            .shared
            .set_view(|view| view.lights = shown.into_iter().collect());
        if lost.is_empty() {
            return;
        }
        tokio::spawn(join_all(lost.into_iter().map(Sink::close)));
        self.publish();
    }

    /// Closes every stream, puts each light back, and reports the fault.
    async fn fail(self, fault: Fault) -> Vec<Box<dyn Sink>> {
        tracing::warn!(code = %fault.code, message = %fault.message, "DreamView stops");
        let shared = Arc::clone(&self.parts.shared);
        let sinks = self.parts.outs.into_iter().filter_map(|out| out.sink);
        join_all(sinks.map(Sink::close)).await;
        shared.own(false);
        shared.update(|status| {
            status.state = State::Failed;
            status.fault = Some(fault);
        });
        Vec::new()
    }
}

/// A fault that passes waits for the feed. Any other fault stops the run.
/// `true`: the feed is lost.
fn watch(lost: &mut Option<Wait>, fault: Option<CaptureError>) -> Result<bool, Fault> {
    if let Some(fault) = fault {
        if !mend::passes(fault.kind) {
            return Err(fault.into());
        }
        lost.get_or_insert_with(|| Wait::new(fault.into(), Instant::now(), mend::FEED_RETRY));
    }
    Ok(lost.is_some())
}
