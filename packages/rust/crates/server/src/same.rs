//! Whether a light that `ble` reaches is a light that `lan` reaches.

use govee_toolkit::codec::Device;
use govee_toolkit::transport::Discovered;
use govee_toolkit::{Catalog, DeviceId, Govee, Mode};

use crate::devices::Sdk;
use crate::setup::provisions;

/// A light that `lan` reaches: its identity and its SKU, when known.
pub(crate) type Known = (DeviceId, Option<String>);

/// The lights of `config.yaml`, from the configuration of `main`.
pub(crate) fn configured(sdk: &Sdk, main: &Govee) -> Vec<Known> {
    sdk.config(main)
        .map(|config| {
            config
                .devices
                .iter()
                .map(|(id, entry)| (id.clone(), entry.sku.clone()))
                .collect()
        })
        .unwrap_or_default()
}

/// Each light that a `ble` scan heard and that the setup can put on the
/// network, with its device file.
pub(crate) fn provisioned(
    catalog: &Catalog,
    heard: Vec<Discovered>,
) -> impl Iterator<Item = (Discovered, &Device)> {
    heard.into_iter().filter_map(|discovered| {
        let file = catalog.device(&discovered.sku).ok()?;
        provisions(file).then_some((discovered, file))
    })
}

/// Whether `known` has the SKU `sku` and the identity that the `advertised`
/// name ends with.
pub(crate) fn known(known: &Known, sku: &str, advertised: Option<&str>) -> bool {
    let (id, known_sku) = known;
    known_sku
        .as_deref()
        .is_some_and(|known_sku| known_sku.eq_ignore_ascii_case(sku))
        && advertised.is_some_and(|name| name_matches(name, id.as_str()))
}

/// The Wi-Fi MAC that the light `id` gives over `ble`, or `None` when it does
/// not answer.
///
/// # Errors
///
/// When `govee` has no handle for `id`.
pub(crate) async fn wifi_mac(
    govee: &Govee,
    id: &DeviceId,
) -> govee_toolkit::Result<Option<[u8; 6]>> {
    let handle = govee.device(id.as_str(), Some(Mode::Ble))?;
    Ok(handle.wifi_mac().await.ok())
}

/// Whether a `lan` identity ends with the Wi-Fi MAC. It does on some models
/// only.
pub(crate) fn ends_with(id: &str, mac: [u8; 6]) -> bool {
    let digits: Vec<u8> = id
        .bytes()
        .filter(u8::is_ascii_hexdigit)
        .map(|b| b.to_ascii_uppercase())
        .collect();
    let wanted: Vec<u8> = mac
        .iter()
        .flat_map(|byte| format!("{byte:02X}").into_bytes())
        .collect();
    digits.len() >= wanted.len() && digits.ends_with(&wanted)
}

/// Whether the four hex digits that end an advertised name match the last two
/// bytes of a `lan` identity. A `GV` name carries the last byte one higher.
/// `docs/protocol/ble.md` 1.3.
pub(crate) fn name_matches(name: &str, id: &str) -> bool {
    let digits: String = name
        .chars()
        .rev()
        .take(4)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    let Ok(heard) = u16::from_str_radix(&digits, 16) else {
        return false;
    };
    let bytes: Vec<u8> = id
        .split(':')
        .filter_map(|part| u8::from_str_radix(part, 16).ok())
        .collect();
    let [.., high, low] = bytes[..] else {
        return false;
    };
    let tail = u16::from_be_bytes([high, low]);
    heard == tail || heard == u16::from_be_bytes([high, low.wrapping_add(1)])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_advertised_name_ends_with_the_lan_identity() {
        assert!(name_matches("Govee_H6022_646E", "1C:8B:C4:A2:C0:46:64:6E"));
        assert!(name_matches("GBK_H61A0_6BAF", "D4:AD:D4:AD:FC:7F:6B:AF"));
        // A `GV` name carries the last byte one higher.
        assert!(name_matches("GVH600812E5", "34:B9:D4:13:68:61:12:E4"));
        assert!(!name_matches("GVH6008497B", "34:B9:D4:13:68:61:12:E4"));
        assert!(!name_matches("Govee", "34:B9:D4:13:68:61:12:E4"));
    }

    #[test]
    fn a_lan_identity_ends_with_the_mac() {
        let mac = [0xc4, 0xa2, 0xc0, 0x46, 0x64, 0x6e];
        assert!(ends_with("1C:8B:C4:A2:C0:46:64:6E", mac));
        assert!(ends_with("1c:8b:c4:a2:c0:46:64:6e", mac));
        assert!(!ends_with("1C:8B:C4:A2:C0:46:64:6F", mac));
        assert!(!ends_with("46:64:6E", mac));
    }
}
