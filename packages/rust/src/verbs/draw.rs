use super::fill;
use crate::codec::{ArgValue, Args};
use crate::device::DeviceHandle;
use crate::error::{Error, Result};
use crate::event::Served;
use crate::stream::resolve::{Painter, Purpose, plan};
use crate::stream::{Resolution, StreamOptions, paint};

/// One drawing of a device's LEDs.
#[derive(Debug, Clone, Copy)]
pub struct Drawing<'a> {
    /// Zero-based LED indices, or `None` for every LED. The other LEDs show
    /// the background.
    pub cells: Option<&'a [u16]>,
    /// One color, or one per cell. Without `cells`, one per zone of
    /// [`Drawing::resolution`], which the SDK spreads over the LEDs.
    pub colors: &'a [[u8; 3]],
    /// The zone count of `colors` where `cells` is `None`.
    pub resolution: Resolution,
    /// Other arguments, by device file name. A missing one takes its
    /// `default:`.
    pub args: &'a Args,
}

impl DeviceHandle<'_> {
    /// Store a drawing of the LEDs. Serves
    /// [`Role::Draw`](crate::codec::Role::Draw). The device keeps playing it
    /// after the sender stops. It arms no channel and renders no zone
    /// interpolation.
    ///
    /// # Errors
    ///
    /// [`Error::NoRoleCommand`], [`Error::NoRoleArg`], [`Error::Codec`],
    /// [`Error::ZoneCountUnknown`], [`Error::ZoneCountUnsupported`],
    /// [`Error::ColorCountMismatch`], and the errors of [`DeviceHandle::send`].
    pub async fn draw(&self, drawing: &Drawing<'_>) -> Result<Served> {
        let call = self.resolve()?;
        let (mode, sku) = (call.mode(), call.sku());
        let plan = plan(
            call.spec(),
            mode,
            &StreamOptions {
                resolution: drawing.resolution,
                ..StreamOptions::default()
            },
            Purpose::Draw,
        )?;
        let Painter::Cells { cells, colors, .. } = &plan.painter else {
            return Err(Error::ZoneCountUnknown {
                sku: sku.to_owned(),
            });
        };

        let mut args = if let Some(list) = drawing.cells {
            let painted = fill(sku, drawing.colors, list.len())?;
            Args::new()
                .zones(cells.as_str(), list.to_vec())
                .rgb(colors.as_str(), painted)
        } else {
            let painted = fill(sku, drawing.colors, plan.zones)?;
            let painted = match plan.spread {
                Some(spread) => spread.apply(&painted),
                None => painted,
            };
            paint::frames(&plan.painter, painted)?
                .pop()
                .unwrap_or_default()
        };
        for name in drawing.args.names() {
            if let Some(value) = drawing.args.get(name) {
                args.insert(name, ArgValue::clone(value));
            }
        }
        call.send(plan.painter.command(), &args).await
    }
}
