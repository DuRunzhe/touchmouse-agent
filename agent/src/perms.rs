//! 授权探测与能力分级。
//!
//! 对应 `docs/onboarding.md`：
//! - macOS：辅助功能（Accessibility）+ 自动化（Automation → System Events）。
//!   自动化用一次轻量 Apple Event 探测，`-1743` 视为未授权。
//! - Linux：X11 无需授权；Wayland 需要 `/dev/uinput` 可写。
//!
//! 探测结果写进 `~/.touchmouse/status.json` 的 `permissions` 字段，供菜单栏 /
//! 托盘 / 本地面板展示；`Permissions::gate` 再据此裁剪 `Welcome.flags`。

use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use crate::inject::cap;

/// 当前会话的注入后端类型（也决定要检查哪种授权）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Platform {
    MacOS,
    X11,
    Wayland,
    Other,
}

impl Platform {
    pub fn as_str(self) -> &'static str {
        match self {
            Platform::MacOS => "macos",
            Platform::X11 => "x11",
            Platform::Wayland => "wayland",
            Platform::Other => "other",
        }
    }

    /// 与 `inject::linux::create` 相同的判定顺序：Wayland 优先于 X11。
    pub fn probe() -> Self {
        if cfg!(target_os = "macos") {
            return Platform::MacOS;
        }
        #[cfg(target_os = "linux")]
        {
            let session = std::env::var("XDG_SESSION_TYPE")
                .unwrap_or_default()
                .to_lowercase();
            if std::env::var_os("WAYLAND_DISPLAY").is_some() || session == "wayland" {
                return Platform::Wayland;
            }
            if std::env::var_os("DISPLAY").is_some() {
                return Platform::X11;
            }
        }
        Platform::Other
    }
}

/// 一次探测得到的授权快照。`None` 表示该平台没有这项检查。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Permissions {
    pub platform: Platform,
    /// macOS 辅助功能；其他平台为 `None`。
    pub accessibility: Option<bool>,
    /// macOS 自动化（System Events）；未探测或非 macOS 为 `None`。
    pub automation: Option<bool>,
    /// Linux `/dev/uinput` 可写；其他平台为 `None`。
    pub uinput: Option<bool>,
}

impl Permissions {
    /// 启动时的快速探测：只检查不会弹窗的项（自动化留待后台轮询）。
    ///
    /// 自动化探测会触发系统授权弹窗，必须放在后台线程，避免卡住启动与配对。
    pub fn initial() -> Self {
        let platform = Platform::probe();
        let mut p = Permissions {
            platform,
            accessibility: None,
            automation: None,
            uinput: None,
        };
        match platform {
            Platform::MacOS => p.accessibility = Some(mac_accessibility()),
            Platform::Wayland => p.uinput = Some(uinput_writable()),
            Platform::X11 | Platform::Other => {}
        }
        p
    }

    /// 完全探测（会触发自动化授权弹窗）；测试与一次性查询用。
    pub fn probe() -> Self {
        let mut p = Permissions::initial();
        if p.platform == Platform::MacOS && p.accessibility == Some(true) {
            p.automation = Some(probe_automation());
        }
        p
    }

    /// 增强手势（App Exposé / 切换桌面 / Launchpad / 显示桌面）当前是否可用。
    ///
    /// macOS 需要自动化权限；Linux 的手势是直接按键，不需要额外授权。
    pub fn system_gestures(&self) -> bool {
        match self.platform {
            Platform::MacOS => self.accessibility == Some(true) && self.automation == Some(true),
            Platform::Wayland => self.uinput == Some(true),
            Platform::X11 | Platform::Other => true,
        }
    }

    /// 按授权状态裁剪能力位：未授权时把对应能力关掉，客户端据此隐藏入口。
    ///
    /// 辅助功能是 macOS 的最低权限：未取得时一律返回 0（状态 A 本来也不展示
    /// 配对信息）。取得后只按自动化授权决定增强手势（bit5）。
    pub fn gate(&self, flags: u32) -> u32 {
        if self.platform == Platform::MacOS && self.accessibility != Some(true) {
            return 0;
        }
        if self.system_gestures() {
            flags | cap::SYSTEM_GESTURES
        } else {
            flags & !cap::SYSTEM_GESTURES
        }
    }

    /// `status.json` 里的 `permissions` 片段。
    pub fn json(&self) -> String {
        format!(
            "{{\"platform\":\"{}\",\"accessibility\":{},\"automation\":{},\"uinput\":{},\
             \"system_gestures\":{}}}",
            self.platform.as_str(),
            opt_bool_json(self.accessibility),
            opt_bool_json(self.automation),
            opt_bool_json(self.uinput),
            self.system_gestures()
        )
    }
}

fn opt_bool_json(v: Option<bool>) -> &'static str {
    match v {
        Some(true) => "true",
        Some(false) => "false",
        None => "null",
    }
}

/// 后台轮询授权状态；变化时回调（用于重写 status.json）。
///
/// 辅助功能 / uinput 每秒检查一次（很便宜）；自动化探测会发 Apple Event，
/// 未授权时每 3 秒一次、已授权时每 30 秒一次，既能及时反映用户操作，
/// 又不会持续轰炸 System Events。`probe_automation == false` 用于 dry-run。
pub fn spawn_watcher<F>(
    initial: Permissions,
    probe_automation_enabled: bool,
    on_change: F,
) -> Arc<Mutex<Permissions>>
where
    F: Fn(&Permissions) + Send + Sync + 'static,
{
    let shared = Arc::new(Mutex::new(initial));
    let state = Arc::clone(&shared);
    thread::spawn(move || {
        let mut current = initial;
        let mut last_auto_probe: Option<Instant> = None;
        loop {
            thread::sleep(Duration::from_secs(1));
            let mut next = current;
            match next.platform {
                Platform::MacOS => {
                    next.accessibility = Some(mac_accessibility());
                    if next.accessibility != Some(true) {
                        // 辅助功能还没有，先不触发自动化弹窗。
                        next.automation = None;
                        last_auto_probe = None;
                    } else if probe_automation_enabled {
                        let interval = if current.automation == Some(true) {
                            Duration::from_secs(30)
                        } else {
                            Duration::from_secs(3)
                        };
                        let due = last_auto_probe
                            .map(|at| at.elapsed() >= interval)
                            .unwrap_or(true);
                        if due {
                            next.automation = Some(probe_automation());
                            last_auto_probe = Some(Instant::now());
                        }
                    }
                }
                Platform::Wayland => next.uinput = Some(uinput_writable()),
                Platform::X11 | Platform::Other => {}
            }
            if next != current {
                current = next;
                *state.lock().unwrap() = next;
                on_change(&next);
            }
        }
    });
    shared
}

#[cfg(target_os = "macos")]
fn mac_accessibility() -> bool {
    crate::inject::macos::is_trusted()
}

#[cfg(not(target_os = "macos"))]
fn mac_accessibility() -> bool {
    true
}

/// 自动化探测用的 AppleScript：只让 System Events 数一下进程，开销极小。
pub const AUTOMATION_PROBE_SCRIPT: &str = "tell application \"System Events\" to count of processes";

/// 对 System Events 发一次轻量 Apple Event。成功即已授权。
///
/// 未授权时 osascript 退出码非 0，stderr 含 `-1743`
/// （errAEEventNotPermitted）。其他失败（例如 osascript 不存在）也按未授权处理，
/// 但会把原因打出来，方便排障。
#[cfg(target_os = "macos")]
pub fn probe_automation() -> bool {
    let output = std::process::Command::new("/usr/bin/osascript")
        .arg("-e")
        .arg(AUTOMATION_PROBE_SCRIPT)
        .output();
    match output {
        Ok(out) if out.status.success() => true,
        Ok(out) => {
            let stderr = String::from_utf8_lossy(&out.stderr);
            if !stderr.contains("-1743") {
                eprintln!(
                    "[tm-agent] 自动化探测失败（非 -1743）：{}",
                    stderr.trim()
                );
            }
            false
        }
        Err(e) => {
            eprintln!("[tm-agent] 无法运行 osascript 探测自动化：{e}");
            false
        }
    }
}

#[cfg(not(target_os = "macos"))]
pub fn probe_automation() -> bool {
    false
}

/// `/dev/uinput` 是否可写。打开一次再关闭即可，不会创建设备。
#[cfg(target_os = "linux")]
pub fn uinput_writable() -> bool {
    use std::fs::OpenOptions;
    match OpenOptions::new().write(true).open("/dev/uinput") {
        Ok(file) => {
            drop(file);
            true
        }
        Err(_) => false,
    }
}

#[cfg(not(target_os = "linux"))]
pub fn uinput_writable() -> bool {
    false
}

/// Linux udev 引导命令（托盘 / 面板 / 终端共用的唯一文案）。
pub const UINPUT_UDEV_COMMAND: &str = "echo 'KERNEL==\"uinput\", GROUP=\"input\", MODE=\"0660\", OPTIONS+=\"static_node=uinput\"' | sudo tee /etc/udev/rules.d/60-touchmouse-uinput.rules\nsudo udevadm control --reload && sudo udevadm trigger\nsudo modprobe uinput\nsudo usermod -aG input \"$USER\"      # 重新登录生效";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_renders_nulls_and_bools() {
        let p = Permissions {
            platform: Platform::MacOS,
            accessibility: Some(true),
            automation: Some(false),
            uinput: None,
        };
        assert_eq!(
            p.json(),
            "{\"platform\":\"macos\",\"accessibility\":true,\"automation\":false,\
             \"uinput\":null,\"system_gestures\":false}"
        );
    }

    #[test]
    fn gate_clears_enhanced_gestures_without_automation() {
        let base = cap::KEYBOARD | cap::TEXT | cap::GESTURES | cap::SYSTEM_GESTURES;
        let denied = Permissions {
            platform: Platform::MacOS,
            accessibility: Some(true),
            automation: Some(false),
            uinput: None,
        };
        assert_eq!(denied.gate(base), base & !cap::SYSTEM_GESTURES);

        let granted = Permissions {
            automation: Some(true),
            ..denied
        };
        assert_eq!(granted.gate(base), base);
    }

    #[test]
    fn gate_without_accessibility_declares_nothing() {
        let p = Permissions {
            platform: Platform::MacOS,
            accessibility: Some(false),
            automation: None,
            uinput: None,
        };
        let base = cap::ALL_BASIC | cap::EDGE_GESTURES;
        assert_eq!(p.gate(base), 0);
    }

    #[test]
    fn linux_wayland_requires_uinput_for_system_gestures() {
        let restricted = Permissions {
            platform: Platform::Wayland,
            accessibility: None,
            automation: None,
            uinput: Some(false),
        };
        assert!(!restricted.system_gestures());
        let ok = Permissions {
            uinput: Some(true),
            ..restricted
        };
        assert!(ok.system_gestures());
    }

    #[test]
    fn x11_has_system_gestures_without_permissions() {
        let p = Permissions {
            platform: Platform::X11,
            accessibility: None,
            automation: None,
            uinput: None,
        };
        assert!(p.system_gestures());
        assert_eq!(p.gate(0), cap::SYSTEM_GESTURES);
    }
}
