//! The engine: one task, one frame per tick for every light.

use std::sync::Arc;
use std::time::{Duration, SystemTime};

use futures_util::future::join_all;
use tokio::sync::oneshot;
use tokio::time::{Instant, MissedTickBehavior, interval_at};

use super::color::{BLACK, Content, Rgb, content, saturate, smooth, to_bytes};
use super::effects::{self, Look};
use super::rig::{Light, LightState, Rig, Sink};
use super::screen::{Mapper, Target};
use super::settings::{Mode, Settings, SourceKind, Store};
use super::source::{AudioFeed, AudioSource, ScreenFeed, ScreenOptions, Sources};
use super::{Context, Fault, Shared, State};

mod mend;
use mend::{LIGHT_RETRY, Wait};

/// The tick rate of the music mode.
const MUSIC_HZ: f64 = 30.0;

/// The frames per second of `mode`. Each frame goes to each stream, unless
/// the device file measured a lower rate for the light.
pub(crate) fn frame_hz(mode: Mode, settings: &Settings) -> f64 {
    match mode {
        Mode::Screen => f64::from(settings.screen.fps),
        Mode::Music => MUSIC_HZ,
    }
}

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

fn screen_options(settings: &Settings) -> ScreenOptions {
    ScreenOptions {
        display: settings.screen.display.clone(),
        width: capture_width(settings),
        fps: settings.screen.fps,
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
pub(crate) async fn start_feed(
    sources: &Arc<dyn Sources>,
    mode: Mode,
    settings: &Settings,
) -> Result<Feed, Fault> {
    let sources = Arc::clone(sources);
    let started = match mode {
        Mode::Screen => {
            let options = screen_options(settings);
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
    fx: effects::State,
    /// Set while the stream is out and the engine tries to open it again.
    wait: Option<Wait>,
}

impl Out {
    pub(crate) fn new(light: Light, sink: Box<dyn Sink>, seed: u64) -> Self {
        Self {
            light,
            sink: Some(sink),
            colors: Vec::new(),
            fx: effects::State::seeded(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15)),
            wait: None,
        }
    }
}

pub(crate) struct Parts {
    pub(crate) feed: Feed,
    pub(crate) outs: Vec<Out>,
    pub(crate) mapper: Mapper,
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
            content: None,
            seq: 0,
            lost: None,
            wall: SystemTime::now(),
            lock: false,
            checked: Instant::now(),
        }
    }

    fn hz(&self) -> f64 {
        let mode = match self.parts.feed {
            Feed::Screen(_) => Mode::Screen,
            Feed::Audio(_) => Mode::Music,
        };
        frame_hz(mode, &self.parts.settings)
    }

    fn period(&self) -> Duration {
        Duration::from_secs_f64(1.0 / self.hz())
    }

    /// Answers the streams that are still open.
    pub(crate) async fn run(mut self, mut stop: oneshot::Receiver<()>) -> Vec<Box<dyn Sink>> {
        let mut period = self.period();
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
            if self.period() != period {
                period = self.period();
                ticker = interval_at(Instant::now() + period, period);
                ticker.set_missed_tick_behavior(MissedTickBehavior::Skip);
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
                if screen_options(&before) != screen_options(&next) {
                    self.restart(Mode::Screen).await?;
                }
                if (old.mapping, &old.grid, &before.room) != (new.mapping, &new.grid, &next.room) {
                    let targets = self.targets();
                    self.parts.mapper = self.parts.context.mapper(&next, &targets)?;
                }
            }
            Feed::Audio(_) => {
                if audio_source(&before) != audio_source(&next) {
                    self.restart(Mode::Music).await?;
                }
            }
        }
        Ok(())
    }

    async fn restart(&mut self, mode: Mode) -> Result<(), Fault> {
        self.parts.feed = start_feed(&self.parts.sources, mode, &self.parts.settings).await?;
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
                if let Some(fault) = feed.fault() {
                    if !mend::passes(fault.kind) {
                        return Err(fault.into());
                    }
                    self.lost.get_or_insert_with(|| {
                        Wait::new(fault.into(), Instant::now(), mend::FEED_RETRY)
                    });
                }
                if locked || self.lost.is_some() {
                    self.dark();
                    return Ok(());
                }
                let Some(frame) = feed.latest() else {
                    return Ok(());
                };
                if self.content.is_none() || frame.seq != self.seq {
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
                    let raw = self.parts.mapper.colors(&frame.image, area, index);
                    out.colors.resize(raw.len(), BLACK);
                    for (kept, now) in out.colors.iter_mut().zip(raw) {
                        *kept = smooth(*kept, saturate(now, amount), keep);
                    }
                }
                self.parts
                    .shared
                    .set_view(|view| view.screen = Some(frame.image));
            }
            Feed::Audio(feed) => {
                if let Some(fault) = feed.fault() {
                    if !mend::passes(fault.kind) {
                        return Err(fault.into());
                    }
                    self.lost.get_or_insert_with(|| {
                        Wait::new(fault.into(), Instant::now(), mend::FEED_RETRY)
                    });
                }
                if self.lost.is_some() {
                    self.dark();
                    return Ok(());
                }
                let analysis = feed.latest();
                for out in &mut self.parts.outs {
                    let zones = out.sink.as_ref().map_or(0, |sink| sink.zones());
                    out.colors = effects::render(&self.look, &mut out.fx, &analysis, zones, dt);
                }
                self.parts
                    .shared
                    .set_view(|view| view.analysis = Some(analysis));
            }
        }
        self.send(&settings);
        Ok(())
    }

    fn send(&mut self, settings: &Settings) {
        let mut lost = Vec::new();
        let mut shown = Vec::with_capacity(self.parts.outs.len());
        for out in &mut self.parts.outs {
            let Some(sink) = &out.sink else { continue };
            let level = settings.level(&out.light.device);
            let bytes: Vec<[u8; 3]> = out.colors.iter().map(|c| to_bytes(*c, level)).collect();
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
