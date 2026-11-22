//! Platform input injection.

/// `Welcome.flags` 能力位；与 `docs/protocol.md` §2、手机端 App 的 `lib/protocol.dart` 同步。
pub mod cap {
    /// bit0 键盘按键（`Key`）。
    pub const KEYBOARD: u32 = 1 << 0;
    /// bit1 文本输入（`Text`）。
    pub const TEXT: u32 = 1 << 1;
    /// bit2 系统手势（Mission Control、通知中心等）。
    pub const GESTURES: u32 = 1 << 2;
    /// bit3 捏合缩放。
    pub const ZOOM: u32 = 1 << 3;
    /// bit4 边缘手势（仅 macOS：右边缘内滑打开通知中心）。
    pub const EDGE_GESTURES: u32 = 1 << 4;
    /// bit5 增强手势（System Events：App Exposé / 切换桌面 / Launchpad / 显示桌面）。
    /// 需要 macOS「自动化」授权，Linux 上随键盘可用。
    pub const SYSTEM_GESTURES: u32 = 1 << 5;

    /// 后端本身实现的全部能力（授权门控在 `perms::Permissions::gate` 里做）。
    pub const ALL_BASIC: u32 = KEYBOARD | TEXT | GESTURES | ZOOM | SYSTEM_GESTURES;
}

pub trait Injector: Send {
    /// Main display size in points.
    fn screen_size(&self) -> (u32, u32);
    /// Relative pointer movement, in points.
    fn move_by(&mut self, dx: i32, dy: i32);
    fn button(&mut self, button: u8, pressed: bool);
    fn scroll(&mut self, dx: i32, dy: i32);
    fn key(&mut self, usage: u16, pressed: bool, modifiers: u8);

    /// 输入一段文本（虚拟键盘）。未实现的平台给出提示而不是静默丢弃。
    fn text(&mut self, text: &str) {
        eprintln!("[tm-agent] 当前注入后端未实现文本输入：{text:?}");
    }

    /// 系统级手势：1 Mission Control、2 App Exposé、3 左切桌面、4 右切桌面、
    /// 5 Launchpad、6 显示桌面。
    fn gesture(&mut self, kind: u8) {
        eprintln!("[tm-agent] 当前后端未实现手势 {kind}");
    }

    /// 捏合缩放；delta > 0 放大。
    fn zoom(&mut self, delta: i32) {
        eprintln!("[tm-agent] 当前后端未实现缩放 {delta}");
    }

    /// 能力位：见 [`cap`]。后端实现得越全越好，授权门控由 `perms` 负责。
    fn capabilities(&self) -> u32 {
        cap::ALL_BASIC
    }
}

pub fn create(dry_run: bool) -> Box<dyn Injector> {
    if dry_run {
        return Box::new(DryRun::default());
    }
    #[cfg(target_os = "macos")]
    {
        Box::new(macos::MacInjector::new())
    }
    #[cfg(target_os = "linux")]
    {
        match linux::create() {
            Ok(injector) => return injector,
            Err(e) => {
                eprintln!("[tm-agent] Linux 注入器初始化失败：\n{e}");
                std::process::exit(1);
            }
        }
    }
    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    {
        eprintln!("[tm-agent] 当前平台尚未实现注入器（Windows SendInput 计划在 M3）");
        std::process::exit(1);
    }
}

/// Logs instead of touching the real cursor — safe for CI and local testing.
#[derive(Default)]
pub struct DryRun {
    moves: u64,
    pub last: (i32, i32),
}

impl Injector for DryRun {
    fn screen_size(&self) -> (u32, u32) {
        (1512, 982)
    }

    fn move_by(&mut self, dx: i32, dy: i32) {
        self.moves += 1;
        self.last.0 += dx;
        self.last.1 += dy;
        if self.moves % 60 == 0 {
            println!(
                "[dry-run] move #{} delta=({}, {}) cursor=({}, {})",
                self.moves, dx, dy, self.last.0, self.last.1
            );
        }
    }

    fn button(&mut self, button: u8, pressed: bool) {
        println!(
            "[dry-run] button {} {}",
            button,
            if pressed { "down" } else { "up" }
        );
    }

    fn scroll(&mut self, dx: i32, dy: i32) {
        println!("[dry-run] scroll ({}, {})", dx, dy);
    }

    fn key(&mut self, usage: u16, pressed: bool, modifiers: u8) {
        println!(
            "[dry-run] key usage=0x{usage:02x} pressed={pressed} mods=0b{modifiers:04b}"
        );
    }
}

#[cfg(target_os = "macos")]
pub mod macos;

#[cfg(target_os = "linux")]
pub mod linux;
