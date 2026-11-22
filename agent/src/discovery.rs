//! LAN discovery: the agent answers UDP broadcast probes so the phone can
//! find it without typing an IP address.
//!
//! Request  (client → broadcast 255.255.255.255:47654): `TM?1`
//! Reply    (agent → client): `TM!1` | port:u16 | proto:u16 | flags:u8 | name:str
//!
//! `flags` bit0 = the agent requires a pairing token.

use std::net::{IpAddr, Ipv4Addr, SocketAddr, UdpSocket};
use std::thread;
use std::time::{Duration, Instant};

use crate::protocol::{put_string, PROTO_VERSION};

pub const DISCOVERY_PORT: u16 = 47654;
pub const REQUEST: &[u8] = b"TM?1";
const REPLY_MAGIC: &[u8] = b"TM!1";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AgentInfo {
    pub addr: Ipv4Addr,
    pub port: u16,
    pub proto: u16,
    pub requires_token: bool,
    pub name: String,
}

/// Background thread answering discovery probes.
pub fn spawn_responder(control_port: u16, name: String, requires_token: bool) {
    thread::spawn(move || {
        let sock = match UdpSocket::bind((Ipv4Addr::UNSPECIFIED, DISCOVERY_PORT)) {
            Ok(s) => s,
            Err(e) => {
                eprintln!("[tm-agent] 发现服务绑定失败 (udp/{DISCOVERY_PORT}): {e}");
                return;
            }
        };
        let _ = sock.set_broadcast(true);
        println!("[tm-agent] 发现服务已启动 udp/{DISCOVERY_PORT}");

        let mut buf = [0u8; 64];
        loop {
            match sock.recv_from(&mut buf) {
                Ok((n, peer)) => {
                    if &buf[..n] == REQUEST {
                        println!("[tm-agent] 发现请求 ← {peer}");
                        let reply = encode_reply(control_port, &name, requires_token);
                        let _ = sock.send_to(&reply, peer);
                    }
                }
                Err(_) => thread::sleep(Duration::from_millis(50)),
            }
        }
    });
}

pub fn encode_reply(port: u16, name: &str, requires_token: bool) -> Vec<u8> {
    let mut out = Vec::with_capacity(11 + name.len());
    out.extend_from_slice(REPLY_MAGIC);
    out.extend_from_slice(&port.to_le_bytes());
    out.extend_from_slice(&PROTO_VERSION.to_le_bytes());
    out.push(requires_token as u8);
    put_string(&mut out, name);
    out
}

pub fn parse_reply(buf: &[u8], from: SocketAddr) -> Option<AgentInfo> {
    if buf.len() < 11 || &buf[..4] != REPLY_MAGIC {
        return None;
    }
    let port = u16::from_le_bytes(buf[4..6].try_into().ok()?);
    let proto = u16::from_le_bytes(buf[6..8].try_into().ok()?);
    let flags = buf[8];
    let name_len = u16::from_le_bytes(buf[9..11].try_into().ok()?) as usize;
    if buf.len() < 11 + name_len {
        return None;
    }
    let name = String::from_utf8_lossy(&buf[11..11 + name_len]).to_string();
    let IpAddr::V4(addr) = from.ip() else {
        return None;
    };
    Some(AgentInfo {
        addr,
        port,
        proto,
        requires_token: flags & 1 != 0,
        name,
    })
}

/// Broadcast probes and collect replies. Used by `tm-sim --discover`.
pub fn scan(timeout: Duration) -> Vec<AgentInfo> {
    let sock = match UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("发现扫描失败: {e}");
            return Vec::new();
        }
    };
    let _ = sock.set_broadcast(true);
    let _ = sock.set_read_timeout(Some(Duration::from_millis(100)));

    for _ in 0..3 {
        let _ = sock.send_to(REQUEST, (Ipv4Addr::BROADCAST, DISCOVERY_PORT));
        let _ = sock.send_to(REQUEST, (Ipv4Addr::LOCALHOST, DISCOVERY_PORT));
        thread::sleep(Duration::from_millis(60));
    }

    let deadline = Instant::now() + timeout;
    let mut found: Vec<AgentInfo> = Vec::new();
    let mut buf = [0u8; 256];
    while Instant::now() < deadline {
        match sock.recv_from(&mut buf) {
            Ok((n, peer)) => {
                if let Some(info) = parse_reply(&buf[..n], peer) {
                    if !found
                        .iter()
                        .any(|a| a.addr == info.addr && a.port == info.port)
                    {
                        found.push(info);
                    }
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => continue,
            Err(e) if e.kind() == std::io::ErrorKind::TimedOut => continue,
            Err(_) => break,
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn peer() -> SocketAddr {
        "192.168.1.5:5000".parse().unwrap()
    }

    #[test]
    fn reply_roundtrip_with_utf8_name() {
        let buf = encode_reply(47653, "Alice 的 MacBook", true);
        let info = parse_reply(&buf, peer()).unwrap();
        assert_eq!(info.port, 47653);
        assert_eq!(info.proto, PROTO_VERSION);
        assert_eq!(info.name, "Alice 的 MacBook");
        assert!(info.requires_token);
        assert_eq!(info.addr, Ipv4Addr::new(192, 168, 1, 5));
    }

    #[test]
    fn rejects_bad_magic() {
        let mut buf = encode_reply(47653, "Mac", false);
        buf[0] = b'X';
        assert!(parse_reply(&buf, peer()).is_none());
    }

    #[test]
    fn rejects_truncated_name() {
        let buf = encode_reply(47653, "MacBook Pro", true);
        assert!(parse_reply(&buf[..buf.len() - 2], peer()).is_none());
    }

    #[test]
    fn rejects_short_packet() {
        assert!(parse_reply(b"TM!1", peer()).is_none());
    }
}
