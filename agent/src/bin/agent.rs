use std::net::IpAddr;
use std::sync::{Arc, Mutex};

use tm_agent::discovery;
use tm_agent::net::{hostname, local_ipv4};
use tm_agent::panel;
use tm_agent::pairing::{
    ensure_token, is_valid_token, open_accessibility_settings, print_qr, uri, write_status,
    ClientInfo,
};
use tm_agent::perms::{self, Permissions, Platform};
use tm_agent::protocol::DEFAULT_PORT;
use tm_agent::server::{run, Config, SessionHook};

fn main() {
    let mut bind: Option<IpAddr> = None;
    let mut port = DEFAULT_PORT;
    let mut token: Option<String> = None;
    let mut device_name = hostname();
    let mut dry_run = false;
    let mut local_only = false;
    let mut show_qr = true;
    let mut panel_enabled: Option<bool> = None;
    let mut panel_port = panel::DEFAULT_PANEL_PORT;
    let mut prompt_permissions = true;

    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--local" => local_only = true,
            "--lan" => local_only = false,
            "--dry-run" => dry_run = true,
            "--no-qr" => show_qr = false,
            "--panel" => panel_enabled = Some(true),
            "--no-panel" => panel_enabled = Some(false),
            "--panel-port" => {
                i += 1;
                panel_port = args
                    .get(i)
                    .and_then(|s| s.parse().ok())
                    .unwrap_or_else(|| usage("--panel-port 需要一个数字"));
            }
            "--no-prompt" => prompt_permissions = false,
            "--port" => {
                i += 1;
                port = args
                    .get(i)
                    .and_then(|s| s.parse().ok())
                    .unwrap_or_else(|| usage("--port 需要一个数字"));
            }
            "--token" => {
                i += 1;
                token = Some(
                    args.get(i)
                        .cloned()
                        .unwrap_or_else(|| usage("--token 需要一个值")),
                );
            }
            "--name" => {
                i += 1;
                device_name = args
                    .get(i)
                    .cloned()
                    .unwrap_or_else(|| usage("--name 需要一个值"));
            }
            "--bind" => {
                i += 1;
                bind = Some(
                    args.get(i)
                        .and_then(|s| s.parse().ok())
                        .unwrap_or_else(|| usage("--bind 需要一个 IP")),
                );
            }
            "-h" | "--help" => usage(""),
            other => usage(&format!("未知参数: {other}")),
        }
        i += 1;
    }

    if let Some(t) = &token {
        if !is_valid_token(t) {
            eprintln!("[tm-agent] 警告：token 建议为 6 位数字（当前 \"{t}\" 仍可使用）");
        }
    }
    let token = token.unwrap_or_else(ensure_token);

    let bind = bind.unwrap_or(if local_only {
        IpAddr::from([127, 0, 0, 1])
    } else {
        IpAddr::from([0, 0, 0, 0])
    });

    let ip = local_ipv4()
        .map(|v| v.to_string())
        .unwrap_or_else(|| "127.0.0.1".into());

    // 授权探测：辅助功能 / uinput 是同步的（不弹窗）；自动化探测会触发
    // 系统授权弹窗，放到后台轮询线程里做，避免阻塞启动与配对。
    let initial_perms = Permissions::initial();

    // docs/onboarding.md 的原则：未取得最低权限前不展示二维码/配对码。
    // CLI 的最低权限就是 macOS 辅助功能；Linux 没有这个前置条件。
    let pairing_blocked = hide_pairing(&initial_perms, dry_run);

    println!();
    println!("  TouchMouse Agent · {device_name}");
    if pairing_blocked {
        println!("  状态  等待「辅助功能」授权（授权前不显示配对信息）");
    } else {
        println!("  地址  {ip}:{port}   配对码 {token}");
    }
    println!();

    if show_qr {
        if pairing_blocked {
            println!("  在 系统设置 → 隐私与安全性 → 辅助功能 中勾选 TouchMouse");
            println!("  （或运行本程序的终端），授权后重新运行本程序。");
            println!();
        } else {
            print_qr(&uri(&ip, port, &token, &device_name));
            println!("  用 iPhone 扫描上方二维码，或在 App 里选择同名设备并输入配对码。");
            println!();
        }
    }

    print_permissions(&initial_perms);

    if !dry_run && initial_perms.accessibility == Some(false) {
        eprintln!("  ⚠️  未获得「辅助功能」权限：连接成功但指针不会移动。");
        eprintln!("     系统设置 → 隐私与安全性 → 辅助功能，勾选 TouchMouse（或运行本程序的终端）。");
        if prompt_permissions {
            open_accessibility_settings();
            eprintln!("     已为你打开设置面板。");
        }
        eprintln!();
    }
    if dry_run {
        println!("  模式  dry-run（只打印事件，不控制鼠标）\n");
    }

    // 当前手机连接，供 status.json 与后台授权变化共用。
    let client_slot: Arc<Mutex<Option<ClientInfo>>> = Arc::new(Mutex::new(None));

    write_status(&ip, port, &token, &device_name, None, &initial_perms);

    // 后台每秒轮询授权；变化时重写 status.json（菜单栏 / 托盘 / 面板据此切换三态）。
    let watcher = {
        let client_slot = Arc::clone(&client_slot);
        let ip = ip.clone();
        let token = token.clone();
        let device_name = device_name.clone();
        perms::spawn_watcher(initial_perms, !dry_run, move |p| {
            let client = client_slot.lock().unwrap().clone();
            write_status(&ip, port, &token, &device_name, client.as_ref(), p);
        })
    };

    // Linux 默认开面板（没有原生托盘）；macOS 默认用菜单栏，--panel 可强开。
    let panel_on = panel_enabled.unwrap_or(cfg!(target_os = "linux"));
    if panel_on {
        panel::spawn(ip.clone(), port, token.clone(), device_name.clone(), panel_port);
    }

    let hook_ip = ip.clone();
    let hook_name = device_name.clone();
    let hook_token = token.clone();
    let hook_client_slot = Arc::clone(&client_slot);
    let hook_perms = Arc::clone(&watcher);
    let on_session: SessionHook = Arc::new(move |client: Option<ClientInfo>| {
        *hook_client_slot.lock().unwrap() = client;
        let perms = *hook_perms.lock().unwrap();
        let client = hook_client_slot.lock().unwrap().clone();
        write_status(&hook_ip, port, &hook_token, &hook_name, client.as_ref(), &perms);
    });

    discovery::spawn_responder(port, device_name.clone(), true);

    if let Err(e) = run(Config {
        bind,
        port,
        token: Some(token),
        dry_run,
        on_session: Some(on_session),
        name: device_name.clone(),
        permissions: Some(watcher),
    }) {
        eprintln!("[tm-agent] 启动失败: {e}");
        std::process::exit(1);
    }
}

/// 未取得最低权限前不展示配对信息（`docs/onboarding.md` 的原则）。
///
/// 只有 macOS 辅助功能是 CLI 的硬前置；dry-run 不注入，保留配对输出便于联调。
fn hide_pairing(perms: &Permissions, dry_run: bool) -> bool {
    !dry_run && perms.platform == Platform::MacOS && perms.accessibility != Some(true)
}

/// 启动时打印授权摘要；自动化探测是异步的，这里如实标注「检测中」。
fn print_permissions(p: &Permissions) {
    let state = |v: Option<bool>| match v {
        Some(true) => "已授权",
        Some(false) => "未授权",
        None => "检测中",
    };
    match p.platform {
        Platform::MacOS => {
            println!("  辅助功能  {}", state(p.accessibility));
            println!("  自动化    {}（增强手势）", state(p.automation));
        }
        Platform::Wayland => {
            println!(
                "  uinput    {}",
                if p.uinput == Some(true) {
                    "可写"
                } else {
                    "不可写（键盘 / 手势受限）"
                }
            );
        }
        Platform::X11 => println!("  X11 注入  无需授权"),
        Platform::Other => {}
    }
}

fn usage(err: &str) -> ! {
    if !err.is_empty() {
        eprintln!("错误: {err}\n");
    }
    eprintln!(
        "TouchMouse Agent

用法: tm-agent [选项]

  --local          只监听 127.0.0.1（默认监听局域网 0.0.0.0）
  --bind <IP>      指定监听地址
  --port <PORT>    控制端口，默认 {DEFAULT_PORT}（发现端口 {})
  --token <T>      配对码；不指定则读取/生成 ~/.touchmouse/token
  --name <NAME>    设备显示名，默认取主机名
  --panel          启用本地面板（http://127.0.0.1:47655），Linux 默认开启
  --no-panel       关闭本地面板
  --panel-port <P> 面板端口，默认 {}
  --no-qr          不打印二维码
  --no-prompt      不自动打开「辅助功能」设置
  --dry-run        只打印事件，不真正控制鼠标
  -h, --help       显示帮助",
        tm_agent::discovery::DISCOVERY_PORT,
        panel::DEFAULT_PANEL_PORT
    );
    std::process::exit(if err.is_empty() { 0 } else { 2 });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn perms(platform: Platform, accessibility: Option<bool>) -> Permissions {
        Permissions {
            platform,
            accessibility,
            automation: None,
            uinput: None,
        }
    }

    #[test]
    fn macos_without_accessibility_hides_pairing() {
        assert!(hide_pairing(&perms(Platform::MacOS, Some(false)), false));
        assert!(!hide_pairing(&perms(Platform::MacOS, Some(false)), true));
    }

    #[test]
    fn macos_with_accessibility_shows_pairing() {
        assert!(!hide_pairing(&perms(Platform::MacOS, Some(true)), false));
    }

    #[test]
    fn linux_never_hides_pairing() {
        assert!(!hide_pairing(&perms(Platform::X11, None), false));
        assert!(!hide_pairing(&perms(Platform::Wayland, None), false));
    }
}
