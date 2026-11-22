//! TCP control channel + UDP motion channel server.

use std::io::{self, BufReader, Read, Write};
use std::net::{IpAddr, SocketAddr, TcpListener, TcpStream, UdpSocket};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use crate::inject::{self, Injector};
use crate::perms::Permissions;
use crate::protocol::{
    msg, read_frame, write_frame, ClientMsg, MotionPacket, ProtocolError, ServerMsg,
    PROTO_VERSION,
};

/// 会话变化事件（连接 / 断开），用于同步菜单栏等外部 UI。
pub type SessionHook = Arc<dyn Fn(Option<crate::pairing::ClientInfo>) + Send + Sync>;

pub struct Config {
    pub bind: IpAddr,
    pub port: u16,
    pub token: Option<String>,
    pub dry_run: bool,
    pub on_session: Option<SessionHook>,
    /// 设备名，用于 TCP 探测回包。
    pub name: String,
    /// 实时授权状态：握手时据此裁剪 `Welcome.flags`（例如没有「自动化」时
    /// 关掉增强手势）。由后台轮询线程更新。
    pub permissions: Option<Arc<Mutex<Permissions>>>,
}

struct Session {
    id: u32,
    name: String,
    applied_x: i32,
    applied_y: i32,
    last_seq: u32,
}

struct Shared {
    injector: Mutex<Box<dyn Injector>>,
    session: Mutex<Option<Session>>,
    token: Option<String>,
    next_session: AtomicU32,
    on_session: Option<SessionHook>,
    name: String,
    control_port: u16,
    capabilities: u32,
    permissions: Option<Arc<Mutex<Permissions>>>,
}

pub fn run(cfg: Config) -> io::Result<()> {
    let addr = SocketAddr::new(cfg.bind, cfg.port);
    let tcp = TcpListener::bind(addr)?;
    let udp = UdpSocket::bind(addr)?;

    let injector = inject::create(cfg.dry_run);
    let (w, h) = injector.screen_size();
    let capabilities = injector.capabilities();

    let shared = Arc::new(Shared {
        injector: Mutex::new(injector),
        session: Mutex::new(None),
        token: cfg.token.clone(),
        next_session: AtomicU32::new(1),
        on_session: cfg.on_session.clone(),
        name: cfg.name.clone(),
        control_port: cfg.port,
        capabilities,
        permissions: cfg.permissions.clone(),
    });

    println!("[tm-agent] 主屏 {w}x{h} 点");
    println!(
        "[tm-agent] 监听 tcp/udp {addr}  token={}",
        if cfg.token.is_some() { "已启用" } else { "无（不推荐）" }
    );
    if cfg.token.is_none() && !cfg.bind.is_loopback() {
        println!("[tm-agent] ⚠️  正在对局域网开放且未设置 token，建议加 --token <6位数字>");
    }

    {
        let shared = Arc::clone(&shared);
        thread::spawn(move || udp_loop(udp, shared));
    }

    for incoming in tcp.incoming() {
        match incoming {
            Ok(stream) => {
                let shared = Arc::clone(&shared);
                thread::spawn(move || {
                    let peer = stream
                        .peer_addr()
                        .map(|p| p.to_string())
                        .unwrap_or_else(|_| "?".into());
                    if let Err(e) = handle_conn(stream, Arc::clone(&shared)) {
                        if e.kind() != io::ErrorKind::UnexpectedEof {
                            eprintln!("[tm-agent] {peer} 断开: {e}");
                        }
                    }
                });
            }
            Err(e) => eprintln!("[tm-agent] accept 失败: {e}"),
        }
    }
    Ok(())
}

fn handle_conn(stream: TcpStream, shared: Arc<Shared>) -> io::Result<()> {
    stream.set_nodelay(true)?;
    let peer = stream.peer_addr()?;
    let mut writer = stream.try_clone()?;
    let mut reader = BufReader::new(stream);

    // 先读 2 字节：可能是 TCP 发现探测 "TM?1"，也可能是正常帧长度。
    let mut head = [0u8; 2];
    match reader.read_exact(&mut head) {
        Ok(()) => {}
        Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => return Ok(()),
        Err(e) => return Err(e),
    }
    if &head == b"TM" {
        let mut rest = [0u8; 2];
        reader.read_exact(&mut rest)?;
        if &rest == b"?1" {
            let reply = crate::discovery::encode_reply(shared.control_port, &shared.name, true);
            writer.write_all(&reply)?;
            writer.flush()?;
            return Ok(());
        }
        return Ok(());
    }

    let len = u16::from_le_bytes(head) as usize;
    if len == 0 {
        return Ok(());
    }
    let mut buf = vec![0u8; len];
    reader.read_exact(&mut buf)?;
    let typ = buf[0];
    let payload = buf[1..].to_vec();
    if typ != msg::HELLO {
        send_error(&mut writer, 3, "expected Hello")?;
        return Ok(());
    }

    let (proto, device_id, name, token) =
        match ClientMsg::decode(typ, &payload).map_err(io::Error::from)? {
            ClientMsg::Hello {
                proto,
                device_id,
                name,
                token,
            } => (proto, device_id, name, token),
            _ => unreachable!(),
        };

    if proto != PROTO_VERSION {
        send_error(&mut writer, 1, "protocol version mismatch")?;
        return Ok(());
    }
    if let Some(expected) = &shared.token {
        if token != *expected {
            send_error(&mut writer, 2, "bad token")?;
            eprintln!("[tm-agent] {peer} token 错误");
            return Ok(());
        }
    }

    let session_id = shared.next_session.fetch_add(1, Ordering::SeqCst);
    {
        let mut slot = shared.session.lock().unwrap();
        if let Some(old) = slot.as_ref() {
            println!("[tm-agent] 新设备接入，接管 {}(session={})", old.name, old.id);
        }
        *slot = Some(Session {
            id: session_id,
            name: name.clone(),
            applied_x: 0,
            applied_y: 0,
            last_seq: 0,
        });
    }

    if let Some(hook) = &shared.on_session {
        hook(Some(crate::pairing::ClientInfo {
            name: name.clone(),
            addr: peer.to_string(),
        }));
    }

    let (sw, sh) = shared.injector.lock().unwrap().screen_size();
    // 后端能力 ∩ 当前授权：没有「自动化」时客户端会隐藏增强手势。
    let flags = match &shared.permissions {
        Some(perms) => perms.lock().unwrap().gate(shared.capabilities),
        None => shared.capabilities,
    };
    let (t, p) = ServerMsg::Welcome {
        session: session_id,
        screen_w: sw,
        screen_h: sh,
        flags,
    }
    .encode();
    write_frame(&mut writer, t, &p)?;

    let dev_suffix = hex4(&device_id);
    println!(
        "[tm-agent] {peer} 已连接 name=\"{name}\" id=…{dev_suffix} session={session_id}"
    );

    loop {
        let current = shared.session.lock().unwrap().as_ref().map(|s| s.id);
        if current != Some(session_id) {
            println!("[tm-agent] session {session_id} 已被接管，关闭");
            break;
        }

        let frame = match read_frame(&mut reader) {
            Ok(Some(f)) => f,
            Ok(None) => break,
            Err(e) => return Err(e),
        };
        let (typ, payload) = frame;
        let msg = match ClientMsg::decode(typ, &payload) {
            Ok(m) => m,
            Err(e) => {
                eprintln!("[tm-agent] 协议错误: {e}");
                send_error(&mut writer, 3, &e.0)?;
                break;
            }
        };
        match msg {
            ClientMsg::Ping(t) => {
                let (t2, p2) = ServerMsg::Pong(t).encode();
                write_frame(&mut writer, t2, &p2)?;
            }
            ClientMsg::Button { button, pressed } => {
                shared.injector.lock().unwrap().button(button, pressed)
            }
            ClientMsg::Scroll { dx, dy, phase } => {
                let _ = phase;
                shared
                    .injector
                    .lock()
                    .unwrap()
                    .scroll(dx as i32, dy as i32)
            }
            ClientMsg::Key {
                usage,
                pressed,
                modifiers,
            } => shared
                .injector
                .lock()
                .unwrap()
                .key(usage, pressed, modifiers),
            ClientMsg::Text(text) => shared.injector.lock().unwrap().text(&text),
            ClientMsg::Gesture { kind } => {
                let secs = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_secs())
                    .unwrap_or(0);
                println!("[tm-agent] t={secs} 收到手势 {kind}");
                shared.injector.lock().unwrap().gesture(kind)
            }
            ClientMsg::Zoom { delta } => {
                let secs = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_secs())
                    .unwrap_or(0);
                println!("[tm-agent] t={secs} 收到缩放 {delta}");
                shared.injector.lock().unwrap().zoom(delta as i32)
            }
            ClientMsg::Hello { .. } => {}
        }
    }

    let mut slot = shared.session.lock().unwrap();
    if slot.as_ref().map(|s| s.id) == Some(session_id) {
        *slot = None;
        drop(slot);
        if let Some(hook) = &shared.on_session {
            hook(None);
        }
    }
    println!("[tm-agent] {peer} 连接结束");
    Ok(())
}

fn udp_loop(sock: UdpSocket, shared: Arc<Shared>) {
    let _ = sock.set_read_timeout(Some(Duration::from_millis(500)));
    let mut buf = [0u8; 256];
    loop {
        match sock.recv_from(&mut buf) {
            Ok((n, _)) => {
                let Some(pkt) = MotionPacket::decode(&buf[..n]) else {
                    continue;
                };
                let mut slot = shared.session.lock().unwrap();
                let Some(session) = slot.as_mut() else {
                    continue;
                };
                if session.id != pkt.session || pkt.seq <= session.last_seq {
                    continue;
                }
                session.last_seq = pkt.seq;
                let dx = pkt.x - session.applied_x;
                let dy = pkt.y - session.applied_y;
                if dx != 0 || dy != 0 {
                    session.applied_x = pkt.x;
                    session.applied_y = pkt.y;
                    shared.injector.lock().unwrap().move_by(dx, dy);
                }
            }
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => continue,
            Err(e) if e.kind() == io::ErrorKind::TimedOut => continue,
            Err(e) => {
                eprintln!("[tm-agent] UDP 接收错误: {e}");
                return;
            }
        }
    }
}

fn send_error(stream: &mut TcpStream, code: u8, text: &str) -> io::Result<()> {
    let (t, p) = ServerMsg::Error {
        code,
        msg: text.to_string(),
    }
    .encode();
    write_frame(stream, t, &p)
}

fn hex4(id: &[u8; 16]) -> String {
    id[12..16].iter().map(|b| format!("{b:02x}")).collect()
}

#[allow(dead_code)]
fn _assert_protocol_error_is_io(e: ProtocolError) -> io::Error {
    e.into()
}
