//! The address table of the host: the MAC of each IP on the local network.
//! It relates a light that `ble` reaches to the same light on `lan`, because
//! the `lan` identity ends with the Wi-Fi MAC on some models only.

use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, SocketAddr, UdpSocket};
use std::time::Duration;

use govee_toolkit::DeviceId;
use govee_toolkit::transport::KnownDevice;

/// The discard port. A datagram to it makes the host resolve the MAC of the
/// IP, and a light ignores it.
const DISCARD: u16 = 9;

/// How long the host takes to fill the table after [`prime`], at most.
const RESOLVE: Duration = Duration::from_millis(300);

/// The MAC of each device of `devices` that the table of the host holds.
pub(crate) async fn macs(devices: Vec<KnownDevice>) -> HashMap<DeviceId, [u8; 6]> {
    if devices.is_empty() {
        return HashMap::new();
    }
    let found = tokio::task::spawn_blocking(move || {
        let ips: Vec<(DeviceId, Ipv4Addr)> = devices
            .into_iter()
            .filter_map(|device| Some((device.id, ipv4(&device.endpoint)?)))
            .collect();
        prime(ips.iter().map(|(_, ip)| *ip));
        std::thread::sleep(RESOLVE);
        let table = parse(&read());
        ips.into_iter()
            .filter_map(|(id, ip)| Some((id, *table.get(&ip)?)))
            .collect()
    })
    .await;
    found.unwrap_or_default()
}

fn ipv4(endpoint: &str) -> Option<Ipv4Addr> {
    let ip = endpoint
        .parse::<SocketAddr>()
        .map(|address| address.ip())
        .or_else(|_| endpoint.parse::<IpAddr>())
        .ok()?;
    match ip {
        IpAddr::V4(ip) => Some(ip),
        IpAddr::V6(_) => None,
    }
}

/// Send one empty datagram to each IP. A light that only multicast reached
/// has no entry in the table until the host sends to it.
fn prime(ips: impl Iterator<Item = Ipv4Addr>) {
    let Ok(socket) = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)) else {
        return;
    };
    for ip in ips {
        let _ = socket.send_to(&[], (ip, DISCARD));
    }
}

#[cfg(target_os = "linux")]
fn read() -> String {
    std::fs::read_to_string("/proc/net/arp").unwrap_or_default()
}

#[cfg(not(target_os = "linux"))]
fn read() -> String {
    // `-n` keeps `arp` from a name lookup per entry. Windows has no `-n`.
    let args: &[&str] = if cfg!(windows) { &["-a"] } else { &["-an"] };
    std::process::Command::new("arp")
        .args(args)
        .output()
        .map(|output| String::from_utf8_lossy(&output.stdout).into_owned())
        .unwrap_or_default()
}

/// The table in the output of `arp -an` (macOS, BSD), `arp -a` (Windows) or
/// `/proc/net/arp` (Linux). Each line carries one IPv4 address and one MAC.
fn parse(text: &str) -> HashMap<Ipv4Addr, [u8; 6]> {
    text.lines()
        .filter_map(|line| {
            let mut ip = None;
            let mut mac = None;
            for token in line.split_whitespace() {
                let token = token.trim_matches(|c| c == '(' || c == ')');
                ip = ip.or_else(|| token.parse::<Ipv4Addr>().ok());
                mac = mac.or_else(|| hardware(token));
            }
            Some((ip?, mac?))
        })
        .collect()
}

/// macOS writes `d4:13:8:7d:27:48`, with no leading zero.
fn hardware(token: &str) -> Option<[u8; 6]> {
    let parts: Vec<&str> = token.split([':', '-']).collect();
    if parts.len() != 6 {
        return None;
    }
    let mut mac = [0; 6];
    for (byte, part) in mac.iter_mut().zip(parts) {
        if part.is_empty() || part.len() > 2 {
            return None;
        }
        *byte = u8::from_str_radix(part, 16).ok()?;
    }
    (mac != [0; 6] && mac != [0xff; 6]).then_some(mac)
}

#[cfg(test)]
mod tests {
    use super::*;

    const MAC: [u8; 6] = [0xd4, 0x13, 0x08, 0x7d, 0x27, 0x48];

    fn one(text: &str) -> HashMap<Ipv4Addr, [u8; 6]> {
        parse(text)
    }

    #[test]
    fn reads_the_table_of_each_system() {
        let ip = Ipv4Addr::new(192, 168, 1, 121);
        let macos = "? (192.168.1.121) at d4:13:8:7d:27:48 on en0 ifscope [ethernet]";
        let linux = "IP address       HW type     Flags       HW address            Mask     Device\n\
                     192.168.1.121    0x1         0x2         d4:13:08:7d:27:48     *        eth0";
        let windows = "  192.168.1.121         d4-13-08-7d-27-48     dynamic";
        for text in [macos, linux, windows] {
            assert_eq!(one(text).get(&ip), Some(&MAC), "{text}");
        }
    }

    #[test]
    fn skips_an_incomplete_entry() {
        let text = "? (192.168.1.9) at (incomplete) on en0 ifscope [ethernet]\n\
                    ? (192.168.1.255) at ff:ff:ff:ff:ff:ff on en0 ifscope [ethernet]";
        assert!(parse(text).is_empty());
    }

    #[test]
    fn takes_the_ip_of_an_endpoint() {
        assert_eq!(
            ipv4("192.168.1.121:4003"),
            Some(Ipv4Addr::new(192, 168, 1, 121))
        );
        assert_eq!(ipv4("192.168.1.121"), Some(Ipv4Addr::new(192, 168, 1, 121)));
        assert_eq!(ipv4("[::1]:4003"), None);
        assert_eq!(ipv4("1C:8B:C4:A2:C0:46:64:6E"), None);
    }
}
