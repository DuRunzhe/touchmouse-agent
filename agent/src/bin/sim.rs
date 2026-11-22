//! Simulated touchpad client — drives the agent without an iPhone.

use std::io::BufReader;
use std::net::{TcpStream, UdpSocket};
use std::thread::sleep;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use tm_agent::discovery;
use tm_agent::protocol::{
    read_frame, write_frame, ClientMsg, MotionPacket, ServerMsg, DEFAULT_PORT, PROTO_VERSION,
};

fn main() {
    let mut host = "127.0.0.1".to_string();
    let mut port = DEFAULT_PORT;
    let mut token = String::new();
    let mut seconds = 3.0f64;
    let mut radius = 220.0f64;
    let mut discover = false;
    let mut text: Option<String> = None;
    let mut text_only = false;

    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--host" => {
                i += 1;
                host = args.get(i).cloned().unwrap_or_else(|| usage("--host 需要一个值"));
            }
            "--port" => {
                i += 1;
                port = args
                    .get(i)
                    .and_then(|s| s.parse().ok())
                    .unwrap_or_else(|| usage("--port 需要一个数字"));
            }
            "--token" => {
                i += 1;
                token = args.get(i).cloned().unwrap_or_default();
            }
            "--seconds" => {
                i += 1;
                seconds = args
                    .get(i)
                    .and_then(|s| s.parse().ok())
                    .unwrap_or_else(|| usage("--seconds 需要一个数字"));
            }
            "--radius" => {
                i += 1;
                radius = args
                    .get(i)
                    .and_then(|s| s.parse().ok())
                    .unwrap_or_else(|| usage("--radius 需要一个数字"));
            }
            "--discover" => discover = true,
            "--text-only" => text_only = true,
            "--text" => {
                i += 1;
                text = Some(args.get(i).cloned().unwrap_or_default());
            }
            "-h" | "--help" => usage(""),
            other => usage(&format!("未知参数: {other}")),
        }
        i += 1;
    }

    if discover {
        println!("🔍 正在搜索局域网内的 TouchMouse Agent …");
        let found = discovery::scan(Duration::from_millis(1500));
        if found.is_empty() {
            println!("未发现设备（确认 agent 已启动、在同一网段、防火墙放行 UDP 47654）");
        }
        for info in found {
            println!(
                "  {}  {}:{}  proto={}  需要配对码={}",
                info.name, info.addr, info.port, info.proto, info.requires_token
            );
        }
        return;
    }

    let stream = match TcpStream::connect((host.as_str(), port)) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("连接 {host}:{port} 失败: {e}（agent 是否已启动？）");
            std::process::exit(1);
        }
    };

    if let Err(e) = run(stream, &host, port, &token, seconds, radius, text.as_deref(), text_only) {
        eprintln!("运行出错: {e}");
        std::process::exit(1);
    }
}

fn run(
    stream: TcpStream,
    host: &str,
    port: u16,
    token: &str,
    seconds: f64,
    radius: f64,
    text: Option<&str>,
    text_only: bool,
) -> std::io::Result<()> {
    stream.set_nodelay(true)?;
    let mut writer = stream.try_clone()?;
    let mut reader = BufReader::new(stream);

    let hello = ClientMsg::Hello {
        proto: PROTO_VERSION,
        device_id: [0xAB; 16],
        name: "tm-sim".into(),
        token: token.to_string(),
    };
    let (t, p) = hello.encode();
    write_frame(&mut writer, t, &p)?;

    let Some((t, p)) = read_frame(&mut reader)? else {
        eprintln!("服务端无响应即关闭");
        return Ok(());
    };
    let session = match ServerMsg::decode(t, &p)? {
        ServerMsg::Welcome {
            session,
            screen_w,
            screen_h,
            ..
        } => {
            println!("✅ 已握手  session={session}  主屏={screen_w}x{screen_h}");
            session
        }
        ServerMsg::Error { code, msg } => {
            eprintln!("❌ 服务端拒绝连接 code={code} msg={msg}");
            return Ok(());
        }
        other => {
            eprintln!("❌ 意外的响应: {other:?}");
            return Ok(());
        }
    };

    // Latency probe.
    let t0 = now_ms();
    let (t, p) = ClientMsg::Ping(t0).encode();
    write_frame(&mut writer, t, &p)?;
    if let Some((t, p)) = read_frame(&mut reader)? {
        if let ServerMsg::Pong(v) = ServerMsg::decode(t, &p)? {
            println!("🏓 往返延迟 {} ms", now_ms().saturating_sub(v));
        }
    }

    if text_only {
        if let Some(text) = text {
            let (t, p) = ClientMsg::Text(text.to_string()).encode();
            write_frame(&mut writer, t, &p)?;
            println!("⌨️  已发送文本: {text:?}");
        }
        println!("✅ 完成（仅键盘）");
        return Ok(());
    }

    let udp = UdpSocket::bind("0.0.0.0:0")?;
    let target = (host, port);
    let frames = (seconds * 120.0).max(1.0) as u32;
    println!("🖱️  发送 {frames} 帧圆形轨迹（半径 {radius:.0}，120 Hz）→ {host}:{port}");
    let start = Instant::now();
    for i in 0..frames {
        let angle = i as f64 / 120.0 * std::f64::consts::PI;
        let x = (radius * angle.cos()).round() as i32;
        let y = (radius * angle.sin()).round() as i32;
        let pkt = MotionPacket {
            session,
            seq: i + 1,
            x,
            y,
        };
        udp.send_to(&pkt.encode(), target)?;

        let deadline = start + Duration::from_micros((i as u64 + 1) * 8_333);
        let now = Instant::now();
        if deadline > now {
            sleep(deadline - now);
        }
    }

    // Left click.
    let (t, p) = ClientMsg::Button {
        button: 0,
        pressed: true,
    }
    .encode();
    write_frame(&mut writer, t, &p)?;
    sleep(Duration::from_millis(60));
    let (t, p) = ClientMsg::Button {
        button: 0,
        pressed: false,
    }
    .encode();
    write_frame(&mut writer, t, &p)?;

    // Vertical scroll.
    for phase in [1u8, 2, 2, 3] {
        let (t, p) = ClientMsg::Scroll {
            dx: 0,
            dy: 3,
            phase,
        }
        .encode();
        write_frame(&mut writer, t, &p)?;
        sleep(Duration::from_millis(16));
    }

    if let Some(text) = text {
        let (t, p) = ClientMsg::Text(text.to_string()).encode();
        write_frame(&mut writer, t, &p)?;
        println!("⌨️  已发送文本: {text:?}");
    }

    println!("✅ 完成（点击 + 滚动已发送）");
    Ok(())
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn usage(err: &str) -> ! {
    if !err.is_empty() {
        eprintln!("错误: {err}\n");
    }
    eprintln!(
        "TouchMouse 模拟客户端

用法: tm-sim [选项]

  --host <H>       目标地址，默认 127.0.0.1
  --port <P>       端口，默认 {DEFAULT_PORT}
  --token <T>      配对令牌
  --seconds <S>    指针轨迹时长，默认 3
  --radius <R>     轨迹半径（点），默认 220
  --discover       搜索局域网内的 Agent 后退出
  --text <TEXT>    发送一段文本（测试键盘注入）
  --text-only      只发文本，不动鼠标
  -h, --help       显示帮助"
    );
    std::process::exit(if err.is_empty() { 0 } else { 2 });
}
