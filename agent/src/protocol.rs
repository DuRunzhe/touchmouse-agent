//! TouchMouse wire protocol v0.1.
//!
//! Byte-level spec lives in `docs/protocol.md`; this module is the single
//! source of truth for the Rust side and must stay in sync with
//! 手机端 App 的 `lib/protocol.dart`.

use std::fmt;
use std::io::{self, Read, Write};

pub const PROTO_VERSION: u16 = 1;
pub const DEFAULT_PORT: u16 = 47653;

pub mod msg {
    pub const HELLO: u8 = 0x10;
    pub const BUTTON: u8 = 0x20;
    pub const SCROLL: u8 = 0x21;
    pub const KEY: u8 = 0x22;
    pub const TEXT: u8 = 0x23;
    pub const PING: u8 = 0x30;
    pub const GESTURE: u8 = 0x24;
    pub const ZOOM: u8 = 0x25;

    pub const WELCOME: u8 = 0x90;
    pub const ERROR: u8 = 0x91;
    pub const PONG: u8 = 0x92;

    /// First byte of a UDP motion datagram (also acts as format version).
    pub const UDP_MOTION: u8 = 0x01;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProtocolError(pub String);

impl fmt::Display for ProtocolError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for ProtocolError {}

impl From<ProtocolError> for io::Error {
    fn from(e: ProtocolError) -> Self {
        io::Error::new(io::ErrorKind::InvalidData, e.0)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClientMsg {
    Hello {
        proto: u16,
        device_id: [u8; 16],
        name: String,
        token: String,
    },
    Button {
        /// 0 = left, 1 = right, 2 = middle
        button: u8,
        pressed: bool,
    },
    Scroll {
        dx: i16,
        dy: i16,
        /// 0 = none, 1 = begin, 2 = change, 3 = end, 4 = momentum
        phase: u8,
    },
    Key {
        /// HID usage id, page 0x07
        usage: u16,
        pressed: bool,
        /// bit0 Ctrl, bit1 Shift, bit2 Alt, bit3 Meta
        modifiers: u8,
    },
    Text(String),
    Ping(u64),
    /// 系统级手势（Mission Control、切换桌面等），kind 见 docs/protocol.md。
    Gesture {
        kind: u8,
    },
    /// 捏合缩放，delta > 0 放大。
    Zoom {
        delta: i16,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ServerMsg {
    Welcome {
        session: u32,
        screen_w: u32,
        screen_h: u32,
        flags: u32,
    },
    Error {
        code: u8,
        msg: String,
    },
    Pong(u64),
}

/// UDP motion datagram (17 bytes).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MotionPacket {
    pub session: u32,
    pub seq: u32,
    /// Cumulative pointer x, in desktop points.
    pub x: i32,
    /// Cumulative pointer y, in desktop points.
    pub y: i32,
}

impl MotionPacket {
    pub fn encode(&self) -> [u8; 17] {
        let mut b = [0u8; 17];
        b[0] = msg::UDP_MOTION;
        b[1..5].copy_from_slice(&self.session.to_le_bytes());
        b[5..9].copy_from_slice(&self.seq.to_le_bytes());
        b[9..13].copy_from_slice(&self.x.to_le_bytes());
        b[13..17].copy_from_slice(&self.y.to_le_bytes());
        b
    }

    pub fn decode(buf: &[u8]) -> Option<Self> {
        if buf.len() != 17 || buf[0] != msg::UDP_MOTION {
            return None;
        }
        Some(Self {
            session: u32::from_le_bytes(buf[1..5].try_into().ok()?),
            seq: u32::from_le_bytes(buf[5..9].try_into().ok()?),
            x: i32::from_le_bytes(buf[9..13].try_into().ok()?),
            y: i32::from_le_bytes(buf[13..17].try_into().ok()?),
        })
    }
}

impl ClientMsg {
    /// Returns `(type, payload)`.
    pub fn encode(&self) -> (u8, Vec<u8>) {
        match self {
            ClientMsg::Hello {
                proto,
                device_id,
                name,
                token,
            } => {
                let mut b = Vec::with_capacity(24 + name.len() + token.len());
                b.extend_from_slice(&proto.to_le_bytes());
                b.extend_from_slice(device_id);
                put_string(&mut b, name);
                put_string(&mut b, token);
                (msg::HELLO, b)
            }
            ClientMsg::Button { button, pressed } => {
                (msg::BUTTON, vec![*button, *pressed as u8])
            }
            ClientMsg::Scroll { dx, dy, phase } => {
                let mut b = Vec::with_capacity(5);
                b.extend_from_slice(&dx.to_le_bytes());
                b.extend_from_slice(&dy.to_le_bytes());
                b.push(*phase);
                (msg::SCROLL, b)
            }
            ClientMsg::Key {
                usage,
                pressed,
                modifiers,
            } => (
                msg::KEY,
                [usage.to_le_bytes().as_slice(), &[*pressed as u8, *modifiers]].concat(),
            ),
            ClientMsg::Text(s) => (msg::TEXT, s.as_bytes().to_vec()),
            ClientMsg::Ping(t) => (msg::PING, t.to_le_bytes().to_vec()),
            ClientMsg::Gesture { kind } => (msg::GESTURE, vec![*kind]),
            ClientMsg::Zoom { delta } => (msg::ZOOM, delta.to_le_bytes().to_vec()),
        }
    }

    pub fn decode(typ: u8, payload: &[u8]) -> Result<Self, ProtocolError> {
        let mut c = Cursor::new(payload);
        let m = match typ {
            msg::HELLO => {
                let proto = c.u16()?;
                let mut device_id = [0u8; 16];
                device_id.copy_from_slice(c.take(16)?);
                let name = c.string()?;
                let token = c.string()?;
                ClientMsg::Hello {
                    proto,
                    device_id,
                    name,
                    token,
                }
            }
            msg::BUTTON => ClientMsg::Button {
                button: c.u8()?,
                pressed: c.u8()? != 0,
            },
            msg::SCROLL => ClientMsg::Scroll {
                dx: c.i16()?,
                dy: c.i16()?,
                phase: c.u8()?,
            },
            msg::KEY => ClientMsg::Key {
                usage: c.u16()?,
                pressed: c.u8()? != 0,
                modifiers: c.u8()?,
            },
            msg::TEXT => ClientMsg::Text(c.rest_string()?),
            msg::PING => ClientMsg::Ping(c.u64()?),
            msg::GESTURE => ClientMsg::Gesture { kind: c.u8()? },
            msg::ZOOM => ClientMsg::Zoom { delta: c.i16()? },
            other => {
                return Err(ProtocolError(format!("unknown client message 0x{other:02x}")))
            }
        };
        c.finish()?;
        Ok(m)
    }
}

impl ServerMsg {
    pub fn encode(&self) -> (u8, Vec<u8>) {
        match self {
            ServerMsg::Welcome {
                session,
                screen_w,
                screen_h,
                flags,
            } => {
                let mut b = Vec::with_capacity(16);
                b.extend_from_slice(&session.to_le_bytes());
                b.extend_from_slice(&screen_w.to_le_bytes());
                b.extend_from_slice(&screen_h.to_le_bytes());
                b.extend_from_slice(&flags.to_le_bytes());
                (msg::WELCOME, b)
            }
            ServerMsg::Error { code, msg } => {
                let mut b = Vec::with_capacity(1 + msg.len());
                b.push(*code);
                put_string(&mut b, msg);
                (msg::ERROR, b)
            }
            ServerMsg::Pong(t) => (msg::PONG, t.to_le_bytes().to_vec()),
        }
    }

    pub fn decode(typ: u8, payload: &[u8]) -> Result<Self, ProtocolError> {
        let mut c = Cursor::new(payload);
        let m = match typ {
            msg::WELCOME => ServerMsg::Welcome {
                session: c.u32()?,
                screen_w: c.u32()?,
                screen_h: c.u32()?,
                flags: c.u32()?,
            },
            msg::ERROR => ServerMsg::Error {
                code: c.u8()?,
                msg: c.string()?,
            },
            msg::PONG => ServerMsg::Pong(c.u64()?),
            other => {
                return Err(ProtocolError(format!("unknown server message 0x{other:02x}")))
            }
        };
        c.finish()?;
        Ok(m)
    }
}

/// Write one length-prefixed TCP frame. `len` covers type byte + payload.
pub fn write_frame<W: Write>(w: &mut W, typ: u8, payload: &[u8]) -> io::Result<()> {
    let len = payload.len() + 1;
    if len > u16::MAX as usize {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "frame too large",
        ));
    }
    let mut buf = Vec::with_capacity(len + 2);
    buf.extend_from_slice(&(len as u16).to_le_bytes());
    buf.push(typ);
    buf.extend_from_slice(payload);
    w.write_all(&buf)?;
    w.flush()
}

/// Read one frame. Returns `None` on a clean EOF before any byte.
pub fn read_frame<R: Read>(r: &mut R) -> io::Result<Option<(u8, Vec<u8>)>> {
    let mut hdr = [0u8; 2];
    match r.read_exact(&mut hdr) {
        Ok(()) => {}
        Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => return Ok(None),
        Err(e) => return Err(e),
    }
    let len = u16::from_le_bytes(hdr) as usize;
    if len == 0 {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "empty frame"));
    }
    let mut buf = vec![0u8; len];
    r.read_exact(&mut buf)?;
    let typ = buf[0];
    buf.remove(0);
    Ok(Some((typ, buf)))
}

pub(crate) fn put_string(buf: &mut Vec<u8>, s: &str) {
    let bytes = s.as_bytes();
    let n = bytes.len().min(u16::MAX as usize);
    buf.extend_from_slice(&(n as u16).to_le_bytes());
    buf.extend_from_slice(&bytes[..n]);
}

struct Cursor<'a> {
    buf: &'a [u8],
    pos: usize,
}

impl<'a> Cursor<'a> {
    fn new(buf: &'a [u8]) -> Self {
        Self { buf, pos: 0 }
    }

    fn take(&mut self, n: usize) -> Result<&'a [u8], ProtocolError> {
        if self.pos + n > self.buf.len() {
            return Err(ProtocolError("payload too short".into()));
        }
        let s = &self.buf[self.pos..self.pos + n];
        self.pos += n;
        Ok(s)
    }

    fn u8(&mut self) -> Result<u8, ProtocolError> {
        Ok(self.take(1)?[0])
    }

    fn u16(&mut self) -> Result<u16, ProtocolError> {
        Ok(u16::from_le_bytes(self.take(2)?.try_into().unwrap()))
    }

    fn u32(&mut self) -> Result<u32, ProtocolError> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }

    fn i16(&mut self) -> Result<i16, ProtocolError> {
        Ok(i16::from_le_bytes(self.take(2)?.try_into().unwrap()))
    }

    fn u64(&mut self) -> Result<u64, ProtocolError> {
        Ok(u64::from_le_bytes(self.take(8)?.try_into().unwrap()))
    }

    fn string(&mut self) -> Result<String, ProtocolError> {
        let n = self.u16()? as usize;
        let raw = self.take(n)?;
        String::from_utf8(raw.to_vec()).map_err(|_| ProtocolError("invalid utf-8".into()))
    }

    fn rest_string(&mut self) -> Result<String, ProtocolError> {
        let raw = self.take(self.buf.len() - self.pos)?;
        String::from_utf8(raw.to_vec()).map_err(|_| ProtocolError("invalid utf-8".into()))
    }

    fn finish(self) -> Result<(), ProtocolError> {
        if self.pos == self.buf.len() {
            Ok(())
        } else {
            Err(ProtocolError("trailing bytes in payload".into()))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor as IoCursor;

    #[test]
    fn hello_roundtrip() {
        let m = ClientMsg::Hello {
            proto: PROTO_VERSION,
            device_id: [7u8; 16],
            name: "Alice 的 iPhone".into(),
            token: "123456".into(),
        };
        let (t, p) = m.encode();
        assert_eq!(ClientMsg::decode(t, &p).unwrap(), m);
    }

    #[test]
    fn button_and_scroll_roundtrip() {
        for m in [
            ClientMsg::Button {
                button: 1,
                pressed: true,
            },
            ClientMsg::Scroll {
                dx: -3,
                dy: 12,
                phase: 2,
            },
            ClientMsg::Key {
                usage: 0x04,
                pressed: true,
                modifiers: 0b0011,
            },
            ClientMsg::Ping(42),
            ClientMsg::Text("你好".into()),
            ClientMsg::Gesture { kind: 3 },
            ClientMsg::Zoom { delta: -120 },
        ] {
            let (t, p) = m.encode();
            assert_eq!(ClientMsg::decode(t, &p).unwrap(), m);
        }
    }

    #[test]
    fn welcome_roundtrip() {
        let m = ServerMsg::Welcome {
            session: 12345,
            screen_w: 1512,
            screen_h: 982,
            flags: 0,
        };
        let (t, p) = m.encode();
        assert_eq!(ServerMsg::decode(t, &p).unwrap(), m);
    }

    #[test]
    fn frame_roundtrip() {
        let mut buf = Vec::new();
        let (t, p) = ClientMsg::Ping(9).encode();
        write_frame(&mut buf, t, &p).unwrap();
        let mut r = IoCursor::new(buf);
        let got = read_frame(&mut r).unwrap().unwrap();
        assert_eq!(got.0, msg::PING);
        assert_eq!(ClientMsg::decode(got.0, &got.1).unwrap(), ClientMsg::Ping(9));
        assert!(read_frame(&mut r).unwrap().is_none());
    }

    #[test]
    fn motion_roundtrip() {
        let p = MotionPacket {
            session: 7,
            seq: 99,
            x: -1200,
            y: 640,
        };
        let b = p.encode();
        assert_eq!(b.len(), 17);
        assert_eq!(MotionPacket::decode(&b), Some(p));
        assert_eq!(MotionPacket::decode(&b[..16]), None);
    }

    #[test]
    fn rejects_trailing_bytes() {
        let (t, mut p) = ClientMsg::Button {
            button: 0,
            pressed: false,
        }
        .encode();
        p.push(0xff);
        assert!(ClientMsg::decode(t, &p).is_err());
    }
}
