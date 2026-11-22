//! Local network helpers.

use std::net::{IpAddr, Ipv4Addr, UdpSocket};
use std::process::Command;

/// Best-effort LAN IPv4 of this host.
///
/// A plain `UdpSocket::connect(8.8.8.8)` follows the default route, which on
/// machines with a VPN/TUN lands on a tunnel address the phone cannot reach.
/// So we prefer a real `en*` interface, then fall back to the routing trick.
pub fn local_ipv4() -> Option<Ipv4Addr> {
    if let Some(ip) = from_ifconfig() {
        return Some(ip);
    }
    from_route()
}

fn from_ifconfig() -> Option<Ipv4Addr> {
    let output = Command::new("ifconfig").output().ok()?;
    let text = String::from_utf8_lossy(&output.stdout);

    let mut iface = String::new();
    let mut best: Option<(u8, Ipv4Addr)> = None;

    for line in text.lines() {
        if !line.starts_with(char::is_whitespace) {
            if let Some(name) = line.split(':').next() {
                iface = name.to_string();
            }
        }
        let Some(rest) = line.trim_start().strip_prefix("inet ") else {
            continue;
        };
        let Some(ip) = rest.split_whitespace().next() else {
            continue;
        };
        let Ok(v4) = ip.parse::<Ipv4Addr>() else {
            continue;
        };
        if v4.is_loopback() || v4.is_link_local() || v4.is_unspecified() {
            continue;
        }

        let score = if iface == "en0" {
            0
        } else if iface.starts_with("en") {
            1
        } else if iface.starts_with("utun")
            || iface.starts_with("awdl")
            || iface.starts_with("llw")
            || iface.starts_with("bridge")
            || iface.starts_with("gif")
        {
            8
        } else {
            3
        };

        if best.map(|(s, _)| score < s).unwrap_or(true) {
            best = Some((score, v4));
        }
    }

    best.map(|(_, ip)| ip)
}

fn from_route() -> Option<Ipv4Addr> {
    let sock = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).ok()?;
    sock.connect((Ipv4Addr::new(8, 8, 8, 8), 80)).ok()?;
    match sock.local_addr().ok()?.ip() {
        IpAddr::V4(v4) if !v4.is_loopback() => Some(v4),
        _ => None,
    }
}

pub fn hostname() -> String {
    extern "C" {
        fn gethostname(name: *mut u8, len: usize) -> i32;
    }
    let mut buf = [0u8; 256];
    unsafe {
        if gethostname(buf.as_mut_ptr(), buf.len()) == 0 {
            let end = buf.iter().position(|&b| b == 0).unwrap_or(buf.len());
            let s = String::from_utf8_lossy(&buf[..end]).trim().to_string();
            if !s.is_empty() {
                return s;
            }
        }
    }
    "Mac".to_string()
}
