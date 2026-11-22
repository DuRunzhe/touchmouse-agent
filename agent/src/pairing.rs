//! Pairing: token lifecycle, `touchmouse://pair` URI and terminal QR code.

use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use qrcode::render::unicode;
use qrcode::QrCode;

pub fn token_path() -> PathBuf {
    let home = std::env::var("HOME").unwrap_or_else(|_| ".".into());
    PathBuf::from(home).join(".touchmouse").join("token")
}

/// Reuse `~/.touchmouse/token` if valid, otherwise generate and persist one.
pub fn ensure_token() -> String {
    let path = token_path();
    if let Ok(text) = fs::read_to_string(&path) {
        let token = text.trim();
        if is_valid_token(token) {
            return token.to_string();
        }
    }
    let token = random_token();
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let _ = fs::write(&path, &token);
    token
}

pub fn is_valid_token(token: &str) -> bool {
    token.len() == 6 && token.chars().all(|c| c.is_ascii_digit())
}

fn random_token() -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0);
    let mut x = nanos ^ ((std::process::id() as u64) << 32) ^ 0x9E37_79B9_7F4A_7C15;
    for _ in 0..4 {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
    }
    format!("{:06}", x % 1_000_000)
}

/// `touchmouse://pair?h=192.168.1.5&p=47653&t=123456&n=Mac&v=1`
pub fn uri(host: &str, port: u16, token: &str, name: &str) -> String {
    format!(
        "touchmouse://pair?h={host}&p={port}&t={}&n={}&v=1",
        token,
        percent_encode(name)
    )
}

fn percent_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.as_bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(*b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// Print the QR code assuming a dark terminal background.
pub fn print_qr(text: &str) {
    match QrCode::new(text.as_bytes()) {
        Ok(code) => {
            let rendered = code
                .render::<unicode::Dense1x2>()
                .quiet_zone(true)
                .dark_color(unicode::Dense1x2::Light)
                .light_color(unicode::Dense1x2::Dark)
                .build();
            println!("{rendered}");
        }
        Err(e) => eprintln!("[tm-agent] 二维码生成失败: {e}"),
    }
}

/// Open macOS "Privacy & Security → Accessibility" so the user can grant it.
pub fn open_accessibility_settings() {
    #[cfg(target_os = "macos")]
    {
        use std::process::Command;
        let _ = Command::new("open")
            .arg("x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility")
            .status();
    }
}

/// 当前连接的手机（供菜单栏展示）。
#[derive(Debug, Clone)]
pub struct ClientInfo {
    pub name: String,
    pub addr: String,
}

/// 供菜单栏 App 读取的运行状态（避免解析 stdout）。
///
/// `permissions` 字段对应 `docs/onboarding.md` 的授权状态，菜单栏 / 托盘 /
/// 面板据此决定展示引导还是配对信息。
pub fn write_status(
    ip: &str,
    port: u16,
    token: &str,
    name: &str,
    client: Option<&ClientInfo>,
    permissions: &crate::perms::Permissions,
) {
    let dir = token_path().parent().map(|p| p.to_path_buf());
    let Some(dir) = dir else { return };
    let _ = fs::create_dir_all(&dir);

    let client_json = match client {
        Some(c) => format!(
            "{{\"name\":\"{}\",\"addr\":\"{}\",\"connected_at\":{}}}",
            json_escape(&c.name),
            json_escape(&c.addr),
            now_secs()
        ),
        None => "null".to_string(),
    };

    let json = format!(
        "{{\"ip\":\"{}\",\"port\":{},\"token\":\"{}\",\"name\":\"{}\",\"pid\":{},\
         \"client\":{},\"permissions\":{}}}",
        json_escape(ip),
        port,
        json_escape(token),
        json_escape(name),
        std::process::id(),
        client_json,
        permissions.json()
    );

    // 先写临时文件再 rename，避免菜单栏读到半截 JSON。
    let tmp = dir.join("status.json.tmp");
    let dst = dir.join("status.json");
    if fs::write(&tmp, json).is_ok() {
        let _ = fs::rename(&tmp, &dst);
    }
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn json_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}
