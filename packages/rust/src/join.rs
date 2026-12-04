//! What follows a Wi-Fi transfer over `ble`: the join, and LAN Control. The
//! order lives here and the bytes stay in `devices/*.yaml`.

use std::time::Duration;

use crate::codec::{ArgRole, ArgValue, Args, Device, Mode, Role};
use crate::device::DeviceHandle;
use crate::error::{Error, Result};
use crate::provision::{Provisioned, WifiCredentials};

/// How long a device takes to report the join, at most.
pub const JOIN_TIMEOUT: Duration = Duration::from_secs(60);

const MODE: Mode = Mode::Ble;

/// The status a join report carries when the device is on the network.
const JOINED: i64 = 0;

/// Whether the device reported that it joined the network.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Joined {
    /// The device reported the join.
    Yes,
    /// The device reported that it did not join.
    No,
    /// The device file declares no join report, or no report arrived in
    /// [`JOIN_TIMEOUT`].
    Unknown,
}

impl Joined {
    /// The name this outcome carries wherever a surface reports it.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Yes => "yes",
            Self::No => "no",
            Self::Unknown => "unknown",
        }
    }
}

/// What the SDK did about LAN Control.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LanControl {
    /// The SDK sent the command that turns it on.
    On,
    /// The device file declares no such command. The user turns it on in the
    /// Govee Home app.
    NotDeclared,
}

impl LanControl {
    /// The name this outcome carries wherever a surface reports it.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::On => "on",
            Self::NotDeclared => "not_declared",
        }
    }
}

/// What [`DeviceHandle::join_wifi`] did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WifiSetup {
    /// What the transfer reported.
    pub provisioned: Provisioned,
    /// What the device reported after the transfer.
    pub joined: Joined,
    /// What the SDK did about LAN Control.
    pub lan_control: LanControl,
}

impl DeviceHandle<'_> {
    /// Read the Wi-Fi MAC over `ble`. The identity that the device reports
    /// over `lan` ends with it on some models only, so match the MAC against
    /// the address table of the host, not against that identity.
    ///
    /// Serves [`Role::WifiMac`].
    ///
    /// # Errors
    ///
    /// As for [`DeviceHandle::provision_wifi`], [`Error::NoRoleCommand`] if
    /// the device file claims no `wifi_mac` entry, and [`Error::NoRoleArg`]
    /// if the answer carries no six bytes marked `role: mac`.
    pub async fn wifi_mac(&self) -> Result<[u8; 6]> {
        let (sku, device) = self.over_ble()?;
        let command = role_command(&sku, device, Role::WifiMac)?;
        let field = crate::verbs::arg_for(&sku, device, MODE, command, ArgRole::Mac)?;
        let request = self.govee.encode(&sku, MODE, command, &Args::new())?;
        let reply = self
            .govee
            .transport(self.id(), MODE)?
            .read(self.id(), &request)
            .await?;
        match reply.fields.get(field) {
            Some(ArgValue::Bytes(bytes)) => <[u8; 6]>::try_from(bytes.as_slice()).ok(),
            _ => None,
        }
        .ok_or_else(|| no_role_arg(&sku, command, ArgRole::Mac))
    }

    /// Whether LAN Control is on, read over `ble`.
    ///
    /// Serves [`Role::LanControlState`].
    ///
    /// # Errors
    ///
    /// As for [`DeviceHandle::wifi_mac`], for the `lan_control_state` entry
    /// and its field marked `role: enable`.
    pub async fn lan_control_on(&self) -> Result<bool> {
        let (sku, device) = self.over_ble()?;
        let command = role_command(&sku, device, Role::LanControlState)?;
        let field = crate::verbs::arg_for(&sku, device, MODE, command, ArgRole::Enable)?;
        let request = self.govee.encode(&sku, MODE, command, &Args::new())?;
        let reply = self
            .govee
            .transport(self.id(), MODE)?
            .read(self.id(), &request)
            .await?;
        match reply.fields.get(field) {
            Some(ArgValue::Int(on)) => Ok(*on != 0),
            _ => Err(no_role_arg(&sku, command, ArgRole::Enable)),
        }
    }

    /// Put this device on a Wi-Fi network with
    /// [`DeviceHandle::provision_wifi`], wait for the join report, then turn
    /// LAN Control on.
    ///
    /// Each of the last two steps runs where the device file declares it. The
    /// wait lasts [`JOIN_TIMEOUT`] at most. A report that does not arrive
    /// gives [`Joined::Unknown`] and does not stop the setup.
    ///
    /// Serves [`Role::WifiJoined`] and [`Role::LanControl`].
    ///
    /// # Errors
    ///
    /// As for [`DeviceHandle::provision_wifi`], and [`Error::Transport`] if
    /// the LAN Control command fails.
    pub async fn join_wifi(&self, credentials: &WifiCredentials) -> Result<WifiSetup> {
        let provisioned = self.provision_wifi(credentials).await?;
        let (sku, device) = self.over_ble()?;
        let joined = self.await_join(&sku, device).await?;
        let lan_control = self.turn_lan_control_on(&sku, device).await?;
        Ok(WifiSetup {
            provisioned,
            joined,
            lan_control,
        })
    }

    async fn await_join(&self, sku: &str, device: &Device) -> Result<Joined> {
        let Some(command) = device.command_for(MODE, Role::WifiJoined) else {
            return Ok(Joined::Unknown);
        };
        let field = crate::verbs::arg_for(sku, device, MODE, command, ArgRole::JoinStatus)?;
        let transport = self.govee.transport(self.id(), MODE)?;
        let spec = device.commands.get(MODE).get(command);
        // An entry with a `reply:` and no `frame:` is a report that the device
        // sends unasked.
        let notice = spec
            .filter(|spec| spec.frame.is_none())
            .and_then(|spec| spec.reply.as_deref());
        let answer = if let Some(reply) = notice {
            let layout = crate::codec::reply::Layout::parse(command, reply)?;
            transport.listen(self.id(), &layout, JOIN_TIMEOUT).await
        } else {
            let request = self.govee.encode(sku, MODE, command, &Args::new())?;
            transport
                .read_within(self.id(), &request, JOIN_TIMEOUT)
                .await
        };
        // The device can drop the link while it joins, so a failed read says
        // nothing about the join.
        let reply = match answer {
            Ok(reply) => reply,
            Err(error) => {
                tracing::debug!(id = %self.id(), %error, "no join report");
                return Ok(Joined::Unknown);
            }
        };
        Ok(match reply.fields.get(field) {
            Some(ArgValue::Int(JOINED)) => Joined::Yes,
            Some(ArgValue::Int(_)) => Joined::No,
            _ => Joined::Unknown,
        })
    }

    async fn turn_lan_control_on(&self, sku: &str, device: &Device) -> Result<LanControl> {
        let Some(command) = device.command_for(MODE, Role::LanControl) else {
            return Ok(LanControl::NotDeclared);
        };
        let arg = crate::verbs::arg_for(sku, device, MODE, command, ArgRole::Enable)?;
        let encoded = self
            .govee
            .encode(sku, MODE, command, &Args::new().int(arg, 1))?;
        self.govee
            .transport(self.id(), MODE)?
            .send(self.id(), &encoded, crate::transport::Verify::None)
            .await?;
        Ok(LanControl::On)
    }

    /// The SKU and the device file of a handle that may reach `ble`.
    ///
    /// # Errors
    ///
    /// [`Error::NoModeAvailable`] if `ble` is not enabled for this device or
    /// the handle pins another mode, and the errors of the SKU lookup.
    pub(crate) fn over_ble(&self) -> Result<(String, &Device)> {
        let modes = self.modes();
        let pinned_elsewhere = self.pinned().is_some_and(|mode| mode != MODE);
        if pinned_elsewhere || !modes.contains(&MODE) {
            return Err(Error::NoModeAvailable {
                id: self.id().clone(),
                modes: self
                    .pinned()
                    .map_or_else(|| modes.to_vec(), |mode| vec![mode]),
            });
        }
        let sku = self.govee.sku(self.id())?;
        let device = self.govee.catalog().device(&sku)?;
        Ok((sku, device))
    }
}

fn role_command<'a>(sku: &str, device: &'a Device, role: Role) -> Result<&'a str> {
    device
        .command_for(MODE, role)
        .ok_or_else(|| Error::NoRoleCommand {
            sku: sku.to_owned(),
            mode: MODE,
            role,
        })
}

fn no_role_arg(sku: &str, command: &str, arg_role: ArgRole) -> Error {
    Error::NoRoleArg {
        sku: sku.to_owned(),
        mode: MODE,
        command: command.to_owned(),
        arg_role,
    }
}
