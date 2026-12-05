//! Play an effect the device renders from its own microphone.
//!
//! The host sends nothing per beat: one command starts the effect and the
//! firmware plays it until another command replaces it. No mode declares a
//! command that ends music and stays where it was, so a color, a temperature
//! or the power ends it.

use std::collections::BTreeMap;
use std::sync::OnceLock;

use crate::codec::music::Music as Library;
use crate::codec::{ArgRole, Args, Role};
use crate::device::DeviceHandle;
use crate::error::{Error, Result};
use crate::event::Served;
use crate::verbs::Supported;

/// What to play, in the terms the device file declares.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Music {
    /// Which effect, in the range the argument's `range:` gives. The
    /// identifiers are the mode's own, and no device file maps one to what the
    /// device renders.
    pub effect: i64,
    /// How loud the sound must be for the device to answer it, in the unit the
    /// argument's `range:` gives. Dropped where the entry declares no such
    /// argument.
    pub sensitivity: i64,
    /// Render in fades rather than on the beat.
    pub soft: bool,
    /// The color to impose. `None` leaves the colors to the firmware.
    pub color: Option<[u8; 3]>,
}

impl Default for Music {
    /// Effect `0`, sensitivity `50`, on the beat, and the colors left to the
    /// firmware. Every surface takes these.
    fn default() -> Self {
        Self {
            effect: 0,
            sensitivity: 50,
            soft: false,
            color: None,
        }
    }
}

impl Music {
    /// `effect`, with the default of [`Music::default`] for each field left
    /// `None`.
    #[must_use]
    pub fn new(
        effect: i64,
        sensitivity: Option<i64>,
        soft: Option<bool>,
        color: Option<[u8; 3]>,
    ) -> Self {
        let default = Self::default();
        Self {
            effect,
            sensitivity: sensitivity.unwrap_or(default.sensitivity),
            soft: soft.unwrap_or(default.soft),
            color,
        }
    }
}

/// The controls of an effect of `devices/music/`, for
/// [`DeviceHandle::music_with`]. Empty takes the defaults of the effect.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MusicControls {
    /// The color list of a transfer. Empty sends the list of the library.
    pub colors: Vec<[u8; 3]>,
    /// By key of `devices/music/controls.yaml`. A control left out takes its
    /// default.
    pub values: BTreeMap<String, i64>,
}

impl MusicControls {
    fn is_empty(&self) -> bool {
        self.colors.is_empty() && self.values.is_empty()
    }
}

/// The embedded library, read once.
///
/// # Errors
///
/// As for [`Library::embedded`].
fn library() -> Result<&'static Library> {
    static LIBRARY: OnceLock<Library> = OnceLock::new();
    if let Some(library) = LIBRARY.get() {
        return Ok(library);
    }
    let library = Library::embedded()?;
    Ok(LIBRARY.get_or_init(|| library))
}

impl DeviceHandle<'_> {
    /// Play `music.effect` as the phone controller does. An effect that
    /// `devices/music/` gives a transfer goes out over [`Role::MusicTransfer`]
    /// with `controls`, and `music.soft` and `music.color` do not apply. Any
    /// other effect goes out as [`DeviceHandle::music`], and takes no
    /// controls.
    ///
    /// Serves [`Role::MusicTransfer`].
    ///
    /// # Errors
    ///
    /// As for [`DeviceHandle::music`]. For a transfer: as for
    /// [`DeviceHandle::power`] on `role: music_transfer`, and
    /// [`crate::codec::Error::MusicParam`] for a control the effect does not
    /// take, a value out of its bounds, a color list out of its bounds, or a
    /// device file with no `draw` entry to give the LED count. Controls on an
    /// effect with no transfer fail the same way.
    pub async fn music_with(&self, music: &Music, controls: &MusicControls) -> Result<Served> {
        let call = self.resolve()?;
        let library = library()?;
        let found = library.entry(call.sku(), music.effect);
        let Some((key, transfer)) = found.and_then(|entry| {
            let transfer = entry.transfer.as_ref()?;
            Some((entry.effect.as_str(), transfer))
        }) else {
            if !controls.is_empty() {
                let effect =
                    found.map_or_else(|| music.effect.to_string(), |entry| entry.effect.clone());
                return Err(param(&effect, "the effect takes no controls".to_owned()));
            }
            return self.music(music).await;
        };
        let entry = self.role_entry(Role::MusicTransfer)?;
        let leds = Supported::of(entry.device(), entry.mode())
            .draw
            .and_then(|cells| i64::try_from(cells).ok());
        let tail = transfer.tail(key, &library.controls, leds, &controls.values)?;
        let colors = if controls.colors.is_empty() {
            transfer.colors.default.clone()
        } else {
            controls.colors.clone()
        };
        let [fewest, most] = transfer.colors.range;
        if !(fewest..=most).contains(&colors.len()) {
            return Err(param(
                key,
                format!("{} colors, outside {fewest}..={most}", colors.len()),
            ));
        }
        let count = i64::try_from(colors.len()).unwrap_or(i64::MAX);
        let mut args = Args::new()
            .int(entry.arg(ArgRole::Effect)?, music.effect)
            .int(entry.arg(ArgRole::ColorCount)?, count)
            .bytes(entry.arg(ArgRole::EffectParams)?, tail);
        args = args.rgb(entry.arg(ArgRole::Colors)?, colors);
        if let Some(name) = entry.marked(ArgRole::Sensitivity) {
            args = args.int(name, music.sensitivity);
        }
        entry.send(&args).await
    }

    /// Play a music effect.
    ///
    /// An identifier the entry accepts is not one the device renders: firmware
    /// takes a value, reads it back and plays nothing. The entry's `notes:`
    /// record what one unit did.
    ///
    /// Serves [`Role::Music`].
    ///
    /// # Errors
    ///
    /// As for [`DeviceHandle::power`], for the command marked `role: music`
    /// and its argument marked `role: effect`. A value outside the declared
    /// range is an error, never a clamp.
    pub async fn music(&self, music: &Music) -> Result<Served> {
        let entry = self.role_entry(Role::Music)?;
        let mut args = Args::new().int(entry.arg(ArgRole::Effect)?, music.effect);

        let rgb = music.color.unwrap_or_default();
        let optional = [
            (ArgRole::Sensitivity, music.sensitivity),
            (ArgRole::Soft, i64::from(music.soft)),
            (ArgRole::ColorMode, i64::from(music.color.is_some())),
            (ArgRole::Red, i64::from(rgb[0])),
            (ArgRole::Green, i64::from(rgb[1])),
            (ArgRole::Blue, i64::from(rgb[2])),
        ];
        for (arg_role, value) in optional {
            if let Some(name) = entry.marked(arg_role) {
                args = args.int(name, value);
            }
        }

        entry.send(&args).await
    }
}

fn param(effect: &str, reason: String) -> Error {
    Error::Codec(crate::codec::Error::MusicParam {
        effect: effect.to_owned(),
        reason,
    })
}
