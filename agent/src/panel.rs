//! 本地面板：`http://127.0.0.1:47655` 显示状态、配对二维码与配对码。
//!
//! 只绑定回环地址；不引入 HTTP 框架，够用即可。Linux 上没有原生托盘时，
//! 这是最轻的图形入口（配 `.desktop` 双击打开）。

use std::io::{Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::thread;

use qrcode::render::svg;
use qrcode::{Color, QrCode};

use crate::pairing::uri;

pub const DEFAULT_PANEL_PORT: u16 = 47655;

pub fn spawn(ip: String, port: u16, token: String, name: String, panel_port: u16) {
    thread::spawn(move || {
        let listener = match TcpListener::bind((Ipv4Addr::LOCALHOST, panel_port)) {
            Ok(l) => l,
            Err(e) => {
                eprintln!("[tm-agent] 面板启动失败（127.0.0.1:{panel_port}）：{e}");
                return;
            }
        };
        println!("[tm-agent] 面板 http://127.0.0.1:{panel_port}");

        let qr_uri = uri(&ip, port, &token, &name);
        let qr_svg = QrCode::new(qr_uri.as_bytes())
            .map(|code| {
                code.render::<svg::Color>()
                    .min_dimensions(220, 220)
                    .dark_color(svg::Color("#111111"))
                    .light_color(svg::Color("#ffffff"))
                    .build()
            })
            .unwrap_or_default();

        let page = page_html(&qr_svg);
        let qr_bmp = QrCode::new(qr_uri.as_bytes())
            .map(|code| qr_bmp(&code, 8))
            .unwrap_or_default();

        for stream in listener.incoming() {
            let Ok(stream) = stream else { continue };
            let page = page.clone();
            let qr = qr_svg.clone();
            let bmp = qr_bmp.clone();
            thread::spawn(move || {
                let _ = handle(stream, &page, &qr, &bmp);
            });
        }
    });
}

fn handle(
    mut stream: TcpStream,
    page: &str,
    qr_svg: &str,
    qr_bmp: &[u8],
) -> std::io::Result<()> {
    let mut buf = [0u8; 2048];
    let n = stream.read(&mut buf)?;
    let request = String::from_utf8_lossy(&buf[..n]);
    let path = request
        .lines()
        .next()
        .and_then(|line| line.split_whitespace().nth(1))
        .unwrap_or("/");

    let (status, content_type, body): (&str, &str, Vec<u8>) = match path {
        "/" => ("200 OK", "text/html; charset=utf-8", page.as_bytes().to_vec()),
        "/qr.svg" => ("200 OK", "image/svg+xml", qr_svg.as_bytes().to_vec()),
        "/qr.bmp" => ("200 OK", "image/bmp", qr_bmp.to_vec()),
        "/api/status" => {
            let file = crate::pairing::token_path()
                .parent()
                .map(|d| d.join("status.json"));
            match file.and_then(|p| std::fs::read_to_string(p).ok()) {
                Some(json) => ("200 OK", "application/json; charset=utf-8", json.into_bytes()),
                None => (
                    "503 Service Unavailable",
                    "application/json",
                    b"{\"error\":\"no status\"}".to_vec(),
                ),
            }
        }
        _ => ("404 Not Found", "text/plain; charset=utf-8", b"not found".to_vec()),
    };

    let header = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\n\
         Cache-Control: no-store\r\nConnection: close\r\n\r\n",
        body.len()
    );
    stream.write_all(header.as_bytes())?;
    stream.write_all(&body)?;
    stream.flush()
}

fn page_html(qr_svg: &str) -> String {
    let udev = html_escape(crate::perms::UINPUT_UDEV_COMMAND);
    format!(
        r#"<!doctype html>
<html lang="zh-CN"><head><meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1">
<title>TouchMouse</title>
<style>
  :root {{ color-scheme: dark; }}
  [hidden] {{ display: none !important; }}
  body {{ margin:0; font-family:-apple-system,"PingFang SC",system-ui,sans-serif;
         background:#0b0d12; color:#e8eaf0; display:flex; justify-content:center; }}
  main {{ width:min(720px,92vw); padding:32px 0 48px; }}
  h1 {{ font-size:20px; margin:0 0 4px; }}
  h2 {{ font-size:15px; margin:0 0 10px; }}
  .sub {{ color:#8a90a2; font-size:13px; margin-bottom:24px; }}
  .card {{ background:#141822; border:1px solid #232838; border-radius:14px; padding:20px;
           display:flex; gap:24px; align-items:center; flex-wrap:wrap; margin-bottom:18px; }}
  .card.stack {{ display:block; }}
  .qr {{ background:#fff; padding:10px; border-radius:10px; line-height:0; }}
  .qr svg {{ width:200px; height:200px; display:block; }}
  .meta div {{ margin:6px 0; font-size:14px; }}
  .k {{ color:#8a90a2; font-size:12px; }}
  .code {{ font-family:ui-monospace,Menlo,monospace; font-size:22px; letter-spacing:2px; }}
  .dot {{ display:inline-block; width:9px; height:9px; border-radius:50%; margin-right:8px;
          background:#f0a020; }}
  .dot.on {{ background:#35c759; }}
  .dot.off {{ background:#e5484d; }}
  .hint {{ color:#8a90a2; font-size:12px; margin-top:18px; line-height:1.6; }}
  .perms {{ color:#8a90a2; font-size:12px; }}
  .perms b {{ color:#e8eaf0; font-weight:600; }}
  .steps {{ margin:14px 0 18px; padding:0; list-style:none; }}
  .steps li {{ display:flex; gap:10px; margin:10px 0; font-size:13px; line-height:1.5; }}
  .num {{ flex:none; width:20px; height:20px; border-radius:50%; background:#243049;
          color:#9db7ff; font-size:12px; font-weight:700; display:flex;
          align-items:center; justify-content:center; }}
  pre.cmd {{ background:#0b0d12; border:1px solid #232838; border-radius:10px; padding:12px;
             font-size:12px; line-height:1.6; white-space:pre-wrap; word-break:break-all;
             color:#cfd6e6; margin:10px 0 12px; }}
  button {{ background:#2b3a5e; color:#e8eaf0; border:1px solid #3b4c72; border-radius:9px;
            padding:8px 14px; font-size:13px; cursor:pointer; }}
  button:hover {{ background:#35486f; }}
  a.btn {{ display:inline-block; text-decoration:none; background:#2b3a5e; color:#e8eaf0;
           border:1px solid #3b4c72; border-radius:9px; padding:8px 14px; font-size:13px; }}
  .warn {{ color:#f0a020; }}
  .ok {{ color:#35c759; }}
  .no {{ color:#e5484d; }}
  table.caps {{ width:100%; border-collapse:collapse; font-size:13px; }}
  table.caps th, table.caps td {{ text-align:left; padding:8px 6px; border-bottom:1px solid #232838; }}
  table.caps th {{ color:#8a90a2; font-size:12px; font-weight:500; }}
  table.caps tr.off td {{ color:#6b7280; }}
  table.caps td.state {{ text-align:right; white-space:nowrap; }}
</style></head>
<body><main>
  <h1>TouchMouse</h1>
  <div class="sub">用 iPhone 控制这台电脑 · <span id="clock"></span></div>

  <div class="card">
    <div><span class="dot" id="dot"></span><span id="state">连接中…</span></div>
    <div class="meta"><span class="k">设备</span> <span id="peer">—</span></div>
    <div class="meta" style="flex-basis:100%"><span class="k">授权</span> <span class="perms" id="perms">—</span></div>
  </div>

  <div class="card stack" id="guide-card" hidden>
    <h2 id="guide-title">需要授权</h2>
    <div id="guide-reason" class="hint" style="margin-top:0"></div>
    <ol class="steps" id="guide-steps"></ol>
    <pre class="cmd" id="udev-cmd">{udev}</pre>
    <div style="display:flex; gap:10px; align-items:center; flex-wrap:wrap">
      <button id="copy-cmd" type="button">复制命令</button>
      <a class="btn" id="open-settings" href="x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility" hidden>打开系统设置</a>
      <span class="hint" id="copy-state" style="margin:0"></span>
    </div>
  </div>

  <div class="card" id="pair-card" hidden>
    <div class="qr">{qr_svg}</div>
    <div class="meta">
      <div class="k">地址</div><div id="addr">—</div>
      <div class="k" style="margin-top:12px">配对码</div><div class="code" id="token">—</div>
      <div class="k" style="margin-top:12px">电脑名</div><div id="name">—</div>
    </div>
  </div>

  <div class="card stack">
    <h2>能力</h2>
    <table class="caps">
      <thead><tr><th>能力</th><th>需要</th><th class="state">状态</th></tr></thead>
      <tbody id="caps-body"></tbody>
    </table>
  </div>

  <p class="hint">
    手机与电脑连同一个 Wi-Fi，打开 TouchMouse（iOS），扫描上方二维码；
    或在 App 里选择设备后输入配对码。<br>
    首次连接需在 iOS 设置中允许「本地网络」。
  </p>
</main>
<script>
const fmt = s => s < 60 ? s + " 秒" : (s < 3600 ? Math.floor(s/60) + " 分 " + (s%60) + " 秒"
              : Math.floor(s/3600) + " 小时 " + Math.floor((s%3600)/60) + " 分");
const udevCmd = document.getElementById('udev-cmd').textContent;
const macAccess = x => x === true;
const macAuto = x => x === true;

function guideFor(p) {{
  const platform = (p && p.platform) || 'other';
  const restricted =
    (platform === 'macos' && p.accessibility === false) ||
    (platform === 'wayland' && p.uinput === false);
  if (!restricted) return null;
  if (platform === 'macos') {{
    return {{
      title: '需要「辅助功能」权限',
      reason: 'TouchMouse 还没有获得辅助功能授权，暂时不能控制指针、点击与键盘。授权后会自动继续。',
      steps: ['点下面的按钮打开「系统设置」',
              '在「隐私与安全性 → 辅助功能」中勾选 TouchMouse',
              '回到这里，授权后会自动显示二维码'],
      command: false,
      settings: true,
    }};
  }}
  return {{
    title: '需要 /dev/uinput 写权限',
    reason: 'Wayland 会话下需要 /dev/uinput 权限。当前不可写，键盘与系统手势也会受限。',
    steps: ['运行下面的命令安装 udev 规则（需要 sudo）',
            '重新登录桌面会话，让 input 组生效',
            '回到这里，权限就绪后会自动显示二维码'],
    command: true,
    settings: false,
  }};
}}

function renderCaps(p) {{
  const platform = (p && p.platform) || 'other';
  const restricted =
    (platform === 'macos' && p.accessibility === false) ||
    (platform === 'wayland' && p.uinput === false);
  const accessible = !restricted;
  const enhanced = platform === 'macos'
    ? (accessible && p.automation === true)
    : accessible;
  const needAccessibility = platform === 'macos'
    ? '辅助功能'
    : (platform === 'wayland' ? 'uinput' : '无需授权');
  const needEnhanced = platform === 'macos' ? '辅助功能 + 自动化' : needAccessibility;
  const rows = [
    ['指针 / 点击 / 右键 / 滚动', needAccessibility, accessible],
    ['键盘 / 文本 / 缩放', needAccessibility, accessible],
    ['Mission Control / 通知中心', needAccessibility, accessible],
    ['App Exposé / 切换桌面 / 显示桌面', needEnhanced, enhanced],
  ];
  document.getElementById('caps-body').innerHTML = rows.map(([name, req, ok]) =>
    `<tr class="${{ok ? '' : 'off'}}"><td>${{name}}</td><td>${{req}}</td>` +
    `<td class="state">${{ok ? '<span class="ok">可用</span>' : '<span class="no">受限</span>'}}</td></tr>`
  ).join('');
}}

function renderGuide(p) {{
  const g = guideFor(p);
  const card = document.getElementById('guide-card');
  if (!g) {{
    card.hidden = true;
    document.getElementById('pair-card').hidden = false;
    return;
  }}
  card.hidden = false;
  document.getElementById('pair-card').hidden = true;
  document.getElementById('guide-title').textContent = g.title;
  document.getElementById('guide-reason').textContent = g.reason;
  document.getElementById('guide-steps').innerHTML = g.steps
    .map((t, i) => `<li><span class="num">${{i + 1}}</span><span>${{t}}</span></li>`).join('');
  document.getElementById('udev-cmd').hidden = !g.command;
  document.getElementById('copy-cmd').hidden = !g.command;
  document.getElementById('open-settings').hidden = !g.settings;
}}

function renderPerms(p) {{
  if (!p) {{ document.getElementById('perms').textContent = '—'; return; }}
  const parts = [];
  if (p.accessibility !== null && p.accessibility !== undefined) {{
    parts.push(`<b>${{p.accessibility ? '<span class="ok">辅助功能 ✓</span>' : '<span class="no">辅助功能 ✗</span>'}}</b>`);
  }}
  if (p.automation === true) parts.push('<span class="ok">自动化 ✓</span>');
  else if (p.automation === false) parts.push('<span class="no">自动化 ✗（增强手势受限）</span>');
  else if (p.platform === 'macos') parts.push('自动化 检测中…');
  if (p.uinput === true) parts.push('<span class="ok">uinput ✓</span>');
  else if (p.uinput === false) parts.push('<span class="no">uinput ✗</span>');
  if (p.platform === 'x11') parts.push('X11 无需授权');
  document.getElementById('perms').innerHTML = parts.join(' · ') || '—';
}}

async function tick() {{
  try {{
    const r = await fetch('/api/status', {{cache:'no-store'}});
    const s = await r.json();
    document.getElementById('addr').textContent = s.ip + ':' + s.port;
    document.getElementById('token').textContent = s.token;
    document.getElementById('name').textContent = s.name;
    const dot = document.getElementById('dot');
    const state = document.getElementById('state');
    const peer = document.getElementById('peer');
    if (s.client) {{
      dot.className = 'dot on';
      const secs = Math.max(0, Math.floor(Date.now()/1000) - (s.client.connected_at || 0));
      state.textContent = '已连接 · ' + fmt(secs);
      peer.textContent = s.client.name + '  ' + s.client.addr;
    }} else {{
      dot.className = 'dot';
      state.textContent = '等待连接';
      peer.textContent = '—';
    }}
    const perms = s.permissions || null;
    renderPerms(perms);
    renderCaps(perms);
    renderGuide(perms);
  }} catch (e) {{
    document.getElementById('dot').className = 'dot off';
    document.getElementById('state').textContent = 'Agent 未运行';
  }}
  document.getElementById('clock').textContent = new Date().toLocaleTimeString();
}}

document.getElementById('copy-cmd').addEventListener('click', async () => {{
  const label = document.getElementById('copy-state');
  try {{
    await navigator.clipboard.writeText(udevCmd);
    label.textContent = '已复制';
  }} catch (e) {{
    const ta = document.createElement('textarea');
    ta.value = udevCmd;
    document.body.appendChild(ta);
    ta.select();
    document.execCommand('copy');
    ta.remove();
    label.textContent = '已复制';
  }}
  setTimeout(() => {{ label.textContent = ''; }}, 1800);
}});

tick(); setInterval(tick, 1000);
</script>
</body></html>"#
    )
}

fn html_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 16);
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            c => out.push(c),
        }
    }
    out
}

/// 24 位 BMP：GdkPixbuf 原生支持，托盘端无需 SVG 加载器。
fn qr_bmp(code: &QrCode, scale: usize) -> Vec<u8> {
    let n = code.width();
    let quiet = 4usize;
    let modules = n + quiet * 2;
    let size = modules * scale;
    let row_bytes = (size * 3 + 3) & !3;
    let data_size = row_bytes * size;
    let file_size = 54 + data_size;

    let mut out = Vec::with_capacity(file_size);
    out.extend_from_slice(b"BM");
    out.extend_from_slice(&(file_size as u32).to_le_bytes());
    out.extend_from_slice(&[0u8; 4]);
    out.extend_from_slice(&54u32.to_le_bytes());
    out.extend_from_slice(&40u32.to_le_bytes());
    out.extend_from_slice(&(size as i32).to_le_bytes());
    out.extend_from_slice(&(size as i32).to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&24u16.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&(data_size as u32).to_le_bytes());
    out.extend_from_slice(&2835i32.to_le_bytes());
    out.extend_from_slice(&2835i32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());

    for y in (0..size).rev() {
        let my = y / scale;
        for x in 0..size {
            let mx = x / scale;
            let dark = mx >= quiet
                && my >= quiet
                && mx < modules - quiet
                && my < modules - quiet
                && code[(mx - quiet, my - quiet)] == Color::Dark;
            let v = if dark { 0u8 } else { 255u8 };
            out.extend_from_slice(&[v, v, v]);
        }
        for _ in size * 3..row_bytes {
            out.push(255);
        }
    }
    out
}
