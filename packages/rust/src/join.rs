//! What follows a Wi-Fi transfer over `ble`: the join, and LAN Control. The
//! order lives here and the bytes stay in `devices/*.yaml`.

use std::time::Duration;

use crate::codec::{ArgRole, ArgValue, Args, Device, Mode, Role};
use crate::device::DeviceHandle;
use crate::error::{Error, Result};
use crate::provision::{Provisioned, WifiCredentials, command_named, no_role_arg};

/// How long a device takes to report the join, at most.
pub const JOIN_TIMEOUT: Duration = Duration::from_secs(60);

const MODE: Mode = Mode::Ble;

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
    /// Read the Wi-Fi MAC over `ble`. Match it against the address table of
    /// the host: the `lan` identity ends with it on some models only.
    ///
    /// Serves [`Role::WifiMac`].
    ///
    /// # Errors
    ///
    /// As for [`DeviceHandle::provision_wifi`], [`Error::NoRoleCommand`]
    /// without a `wifi_mac` entry, and [`Error::NoRoleArg`] without six bytes
    /// marked `role: mac` in the answer.
    pub async fn wifi_mac(&self) -> Result<[u8; 6]> {
        let (sku, device) = self.over_ble()?;
        let command = command_named(&sku, device, Role::WifiMac)?;
        let field = crate::verbs::arg_for(&sku, device, MODE, command, ArgRole::Mac)?;
        let reply = self.read_role(&sku, command).await?;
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
        let command = command_named(&sku, device, Role::LanControlState)?;
        let field = crate::verbs::arg_for(&sku, device, MODE, command, ArgRole::Enable)?;
        let reply = self.read_role(&sku, command).await?;
        match reply.fields.get(field) {
            Some(ArgValue::Int(on)) => Ok(*on != 0),
            _ => Err(no_role_arg(&sku, command, ArgRole::Enable)),
        }
    }

    /// Run [`DeviceHandle::provision_wifi`], wait for the join report, then
    /// turn LAN Control on. The last two steps run where the device file
    /// declares them. A missing report gives [`Joined::Unknown`] and does not
    /// stop the setup.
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
        let request = self.govee.encode(sku, MODE, command, &Args::new())?;
        let answer = transport
            .read_within(self.id(), &request, JOIN_TIMEOUT)
            .await;
        // The device can drop the link while it joins.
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
        self.send_role(sku, command, &Args::new().int(arg, 1))
            .await?;
        Ok(LanControl::On)
    }

    /// [`Error::NoModeAvailable`] if `ble` is not enabled or the handle pins
    /// another mode.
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
