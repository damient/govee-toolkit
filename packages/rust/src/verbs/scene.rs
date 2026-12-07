use serde::Serialize;

use crate::codec::tone::{TONE_STEPS, turn_color};
use crate::codec::{ArgRole, Args, Device, Mode, Role};
use crate::device::DeviceHandle;
use crate::error::Result;
use crate::event::Served;
use crate::scenes::{self, Scene};

/// One color choice for a scene, as the phone controller offers it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[non_exhaustive]
pub struct Tone {
    /// The turn around the hue circle, in degrees, that
    /// [`DeviceHandle::scene_hue`] takes.
    pub hue: u16,
    /// The palette of the scene after the turn. At most five colors.
    pub colors: Vec<[u8; 3]>,
}

/// The color choices of `scene` on `mode`: one [`Tone`] per step of
/// [`TONE_STEPS`], the first one with the colors of the library. Empty where
/// the entry that plays `scene` does not turn its colors, and for a scene
/// with no color to turn.
#[must_use]
pub fn scene_tones(device: &Device, mode: Mode, scene: &Scene) -> Vec<Tone> {
    let palette = device
        .entries_for(mode, Role::Scene)
        .find(|(_, command)| {
            command
                .range_of(ArgRole::SceneType)
                .is_some_and(|[low, high]| (low..=high).contains(&scene.scene_type))
        })
        .and_then(|(_, command)| command.scene_palette(&scene.param))
        .unwrap_or_default();
    if palette.is_empty() {
        return Vec::new();
    }
    TONE_STEPS
        .iter()
        .map(|&hue| Tone {
            hue,
            colors: palette.iter().map(|&rgb| turn_color(rgb, hue)).collect(),
        })
        .collect()
}

impl DeviceHandle<'_> {
    /// Play `scene`. Serves [`Role::Scene`], or [`Role::SceneBuiltin`] for a
    /// scene with no parameters. The device answers nothing on `lan`: a scene
    /// that it does not play looks like one that it plays.
    ///
    /// # Errors
    ///
    /// As for [`DeviceHandle::power`], and an error for a scene type outside
    /// the range of the `role: scene_type` argument.
    pub async fn scene(&self, scene: &Scene) -> Result<Served> {
        self.scene_hue(scene, 0).await
    }

    /// Play `scene` with its colors turned by `hue` degrees around the hue
    /// circle, as a step of [`scene_tones`] gives it. A turn of 0 plays the
    /// colors of the library.
    ///
    /// # Errors
    ///
    /// As for [`DeviceHandle::scene`]. A turn other than 0 fails on an entry
    /// with no argument marked `role: scene_hue`, on a stored scene, and for
    /// parameters whose colors the entry cannot find.
    pub async fn scene_hue(&self, scene: &Scene, hue: u16) -> Result<Served> {
        let code = i64::from(scene.code);
        if scene.param.is_empty() && hue == 0 {
            let entry = self.role_entry(Role::SceneBuiltin)?;
            let args = Args::new().int(entry.arg(ArgRole::SceneCode)?, code);
            return entry.send(&args).await;
        }
        let entry = self.role_entry_by(Role::Scene, Some(scene.scene_type))?;
        let mut args = Args::new()
            .int(entry.arg(ArgRole::SceneCode)?, code)
            .int(entry.arg(ArgRole::SceneType)?, scene.scene_type)
            .bytes(entry.arg(ArgRole::SceneParam)?, scene.param.clone());
        if hue != 0 {
            args = args.int(entry.arg(ArgRole::SceneHue)?, i64::from(hue));
        }
        entry.send(&args).await
    }

    /// Play the scene of the cached library that [`scenes::find`] matches.
    /// Sends no request to the cloud.
    ///
    /// # Errors
    ///
    /// [`crate::scenes::Error`], then as for [`DeviceHandle::scene`].
    pub async fn scene_named(&self, query: &str) -> Result<Served> {
        let call = self.resolve()?;
        let sku = call.sku();
        let library = scenes::load(sku)?;
        let scene = scenes::find(sku, &library, query)?;
        self.scene(scene).await
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;
    use crate::codec::Catalog;

    fn scene(scene_type: i64, param: Vec<u8>) -> Scene {
        Scene {
            name: "Test".to_owned(),
            category: "Test".to_owned(),
            code: 1,
            scene_type,
            param,
        }
    }

    /// A drawing with red on two cells and green on one.
    fn drawing() -> Vec<u8> {
        let mut out = vec![0x41, 0x01, 0x01, 0x01, 0x64, 0x00, 0x01, 26, 0, 3, 12, 0];
        out.extend([2, 2, 0xFF, 0x00, 0x00, 0, 1, 1, 0x00, 0xFF, 0x00, 2]);
        out.extend([0x32, 0x64, 0xFF, 0x00, 0x01, 0xFF, 0xFF, 0, 0, 0, 0]);
        out
    }

    #[test]
    fn a_drawing_scene_gets_twelve_tones_and_the_first_keeps_its_colors() {
        let catalog = Catalog::embedded().unwrap();
        let device = catalog.devices().find(|d| d.sku == "H6022").unwrap();
        let tones = scene_tones(device, Mode::Lan, &scene(5, drawing()));
        assert_eq!(tones.len(), TONE_STEPS.len());
        assert_eq!(tones[0].colors, vec![[0xFF, 0, 0], [0, 0xFF, 0]]);
        assert_eq!(tones[4].hue, 120);
        assert_eq!(tones[4].colors, vec![[0, 0xFF, 0], [0, 0, 0xFF]]);
    }

    #[test]
    fn an_entry_that_does_not_turn_colors_gives_no_tone() {
        let catalog = Catalog::embedded().unwrap();
        let device = catalog.devices().find(|d| d.sku == "H61A0").unwrap();
        assert_eq!(
            scene_tones(device, Mode::Lan, &scene(2, drawing())),
            Vec::new()
        );
    }
}
