//! macOS injection via CoreGraphics `CGEvent` (HID event tap).
//!
//! Requires the "Accessibility" TCC permission for the host process; without
//! it `CGEventPost` silently does nothing. We detect it at startup and warn.

use std::ffi::{c_char, c_void, CString};

use super::{cap, Injector};

type CGEventRef = *mut c_void;
type CGEventSourceRef = *mut c_void;

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct CGPoint {
    pub x: f64,
    pub y: f64,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct CGSize {
    pub width: f64,
    pub height: f64,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct CGRect {
    pub origin: CGPoint,
    pub size: CGSize,
}

#[link(name = "ApplicationServices", kind = "framework")]
extern "C" {
    fn CGEventCreate(source: CGEventSourceRef) -> CGEventRef;
    fn CGEventGetLocation(event: CGEventRef) -> CGPoint;
    fn CGEventCreateMouseEvent(
        source: CGEventSourceRef,
        mouse_type: u32,
        pos: CGPoint,
        button: u32,
    ) -> CGEventRef;
    fn CGEventCreateScrollWheelEvent2(
        source: CGEventSourceRef,
        units: u32,
        wheel_count: u32,
        wheel1: i32,
        wheel2: i32,
        wheel3: i32,
    ) -> CGEventRef;
    fn CGEventPost(tap: u32, event: CGEventRef);
    fn CGEventCreateKeyboardEvent(
        source: CGEventSourceRef,
        virtual_key: u16,
        key_down: bool,
    ) -> CGEventRef;
    fn CGEventSetFlags(event: CGEventRef, flags: u64);
    fn CGEventKeyboardSetUnicodeString(
        event: CGEventRef,
        string_length: usize,
        unicode_string: *const u16,
    );
    fn CGEventSourceCreate(state: u32) -> CGEventSourceRef;
    fn CGMainDisplayID() -> u32;
    fn CGDisplayBounds(display: u32) -> CGRect;
    fn AXIsProcessTrusted() -> u8;
    fn CFRelease(cf: *const c_void);
}

const K_CG_HID_EVENT_TAP: u32 = 0;
const K_CG_EVENT_LEFT_MOUSE_DOWN: u32 = 1;
const K_CG_EVENT_LEFT_MOUSE_UP: u32 = 2;
const K_CG_EVENT_RIGHT_MOUSE_DOWN: u32 = 3;
const K_CG_EVENT_RIGHT_MOUSE_UP: u32 = 4;
const K_CG_EVENT_MOUSE_MOVED: u32 = 5;
const K_CG_EVENT_LEFT_MOUSE_DRAGGED: u32 = 6;
const K_CG_EVENT_RIGHT_MOUSE_DRAGGED: u32 = 7;
const K_CG_EVENT_OTHER_MOUSE_DOWN: u32 = 25;
const K_CG_EVENT_OTHER_MOUSE_UP: u32 = 26;
const K_CG_EVENT_OTHER_MOUSE_DRAGGED: u32 = 27;

const K_CG_SCROLL_EVENT_UNIT_LINE: u32 = 1;

const FLAG_SHIFT: u64 = 0x0002_0000;
const FLAG_CONTROL: u64 = 0x0004_0000;
const FLAG_ALTERNATE: u64 = 0x0008_0000;
const FLAG_COMMAND: u64 = 0x0010_0000;
const K_CG_EVENT_SOURCE_STATE_HID_SYSTEM_STATE: u32 = 1;

// Accessibility（AX）用于点击菜单栏时钟，打开通知中心。
type AXUIElementRef = *mut c_void;
type CFTypeRef = *const c_void;
type CFStringRef = *const c_void;
type CFArrayRef = *const c_void;

const CF_STRING_ENCODING_UTF8: u32 = 0x0800_0100;
const AX_SUCCESS: i32 = 0;

#[link(name = "CoreFoundation", kind = "framework")]
extern "C" {
    fn CFStringCreateWithCString(
        alloc: CFTypeRef,
        c_str: *const c_char,
        encoding: u32,
    ) -> CFStringRef;
    fn CFStringGetCString(
        string: CFStringRef,
        buffer: *mut c_char,
        buffer_size: isize,
        encoding: u32,
    ) -> u8;
    fn CFArrayGetCount(array: CFArrayRef) -> isize;
    fn CFArrayGetValueAtIndex(array: CFArrayRef, index: isize) -> CFTypeRef;
}

#[link(name = "ApplicationServices", kind = "framework")]
extern "C" {
    fn AXUIElementCreateApplication(pid: i32) -> AXUIElementRef;
    fn AXUIElementCopyAttributeValue(
        element: AXUIElementRef,
        attribute: CFStringRef,
        value: *mut CFTypeRef,
    ) -> i32;
    fn AXUIElementPerformAction(element: AXUIElementRef, action: CFStringRef) -> i32;
}

fn cfstring(s: &str) -> Option<CFStringRef> {
    let c = CString::new(s).ok()?;
    let out = unsafe {
        CFStringCreateWithCString(std::ptr::null(), c.as_ptr(), CF_STRING_ENCODING_UTF8)
    };
    if out.is_null() {
        None
    } else {
        Some(out)
    }
}

fn release(cf: CFTypeRef) {
    if !cf.is_null() {
        unsafe { CFRelease(cf) };
    }
}

/// 读取 AX 字符串属性（调用方不用管 CFString 的生命周期）。
fn string_attr(element: AXUIElementRef, name: &str) -> Option<String> {
    let key = cfstring(name)?;
    let mut value: CFTypeRef = std::ptr::null();
    let err = unsafe { AXUIElementCopyAttributeValue(element, key, &mut value) };
    release(key as CFTypeRef);
    if err != AX_SUCCESS || value.is_null() {
        return None;
    }
    let mut buf = [0 as c_char; 512];
    let ok = unsafe {
        CFStringGetCString(
            value as CFStringRef,
            buf.as_mut_ptr(),
            buf.len() as isize,
            CF_STRING_ENCODING_UTF8,
        )
    };
    release(value);
    if ok == 0 {
        return None;
    }
    Some(
        unsafe { std::ffi::CStr::from_ptr(buf.as_ptr()) }
            .to_string_lossy()
            .into_owned(),
    )
}

fn control_center_pid() -> Option<i32> {
    let out = std::process::Command::new("/usr/bin/pgrep")
        .arg("-x")
        .arg("ControlCenter")
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .next()?
        .trim()
        .parse()
        .ok()
}

/// 点击菜单栏时钟，等价于系统的「打开/关闭通知中心」操作。
///
/// macOS 26 上 `open -b com.apple.notificationcenterui` 只会把进程激活，
/// 不显示面板；点时钟才会真正展开通知中心（再点一次收起）。
fn press_notification_center_clock() -> bool {
    let Some(pid) = control_center_pid() else {
        return false;
    };
    let app = unsafe { AXUIElementCreateApplication(pid) };
    if app.is_null() {
        return false;
    }

    let bar_key = match cfstring("AXExtrasMenuBar") {
        Some(k) => k,
        None => {
            release(app as CFTypeRef);
            return false;
        }
    };
    let mut bar: CFTypeRef = std::ptr::null();
    let err = unsafe { AXUIElementCopyAttributeValue(app, bar_key, &mut bar) };
    release(bar_key as CFTypeRef);
    release(app as CFTypeRef);
    if err != AX_SUCCESS || bar.is_null() {
        return false;
    }

    let children_key = match cfstring("AXChildren") {
        Some(k) => k,
        None => {
            release(bar);
            return false;
        }
    };
    let mut children: CFTypeRef = std::ptr::null();
    let err = unsafe {
        AXUIElementCopyAttributeValue(bar as AXUIElementRef, children_key, &mut children)
    };
    release(children_key as CFTypeRef);
    release(bar);
    if err != AX_SUCCESS || children.is_null() {
        return false;
    }

    let count = unsafe { CFArrayGetCount(children as CFArrayRef) };
    let mut clock: Option<AXUIElementRef> = None;
    for i in 0..count {
        let item =
            unsafe { CFArrayGetValueAtIndex(children as CFArrayRef, i) } as AXUIElementRef;
        if item.is_null() {
            continue;
        }
        // identifier 是本地化无关的稳定标识；description 作为兜底。
        let ident = string_attr(item, "AXIdentifier").unwrap_or_default();
        let desc = string_attr(item, "AXDescription").unwrap_or_default();
        if ident.contains("clock") || desc == "时钟" || desc.eq_ignore_ascii_case("Clock") {
            clock = Some(item);
            break;
        }
    }

    let mut pressed = false;
    if let Some(item) = clock {
        if let Some(press_key) = cfstring("AXPress") {
            pressed = unsafe { AXUIElementPerformAction(item, press_key) } == AX_SUCCESS;
            release(press_key as CFTypeRef);
        }
    }
    release(children);
    pressed
}

const BTN_LEFT: u32 = 0;
const BTN_RIGHT: u32 = 1;
const BTN_OTHER: u32 = 2;

pub struct MacInjector {
    source: CGEventSourceRef,
    pos: CGPoint,
    bounds: CGRect,
    left_down: bool,
    right_down: bool,
    other_down: bool,
}

// The raw CG refs are only touched from the single injector mutex.
unsafe impl Send for MacInjector {}

/// Whether the current process may post HID events (macOS TCC Accessibility).
pub fn is_trusted() -> bool {
    unsafe { AXIsProcessTrusted() != 0 }
}

impl MacInjector {
    pub fn new() -> Self {
        let source = unsafe { CGEventSourceCreate(K_CG_EVENT_SOURCE_STATE_HID_SYSTEM_STATE) };
        let (pos, bounds) = unsafe {
            let ev = CGEventCreate(std::ptr::null_mut());
            let p = if ev.is_null() {
                CGPoint::default()
            } else {
                let p = CGEventGetLocation(ev);
                CFRelease(ev as *const c_void);
                p
            };
            (p, CGDisplayBounds(CGMainDisplayID()))
        };
        if !is_trusted() {
            eprintln!("[tm-agent] ⚠️  未获得「辅助功能」权限，指针不会移动。");
        }
        Self {
            source,
            pos,
            bounds,
            left_down: false,
            right_down: false,
            other_down: false,
        }
    }

    unsafe fn post_mouse(&self, event_type: u32, button: u32, pos: CGPoint) {
        let ev = CGEventCreateMouseEvent(self.source, event_type, pos, button);
        if !ev.is_null() {
            CGEventPost(K_CG_HID_EVENT_TAP, ev);
            CFRelease(ev as *const c_void);
        }
    }

    fn post_key(&self, keycode: u16, down: bool, flags: u64) {
        unsafe {
            let ev = CGEventCreateKeyboardEvent(self.source, keycode, down);
            if !ev.is_null() {
                CGEventSetFlags(ev, flags);
                CGEventPost(K_CG_HID_EVENT_TAP, ev);
                CFRelease(ev as *const c_void);
            }
        }
    }

    /// 发送一个带修饰键的按键：**物理按下**修饰键，再按目标键，最后逆序松开。
    ///
    /// 只给事件设 flags 不足以触发系统的全局快捷键（WindowServer 跟踪的是
    /// 真实修饰键状态），必须补上修饰键自身的 down/up 事件。
    fn combo(&mut self, keycode: u16, flags: u64) {
        let mods: [(u64, u16); 4] = [
            (FLAG_CONTROL, 0x3B),
            (FLAG_SHIFT, 0x38),
            (FLAG_ALTERNATE, 0x3A),
            (FLAG_COMMAND, 0x37),
        ];
        let mut pressed: Vec<(u64, u16)> = Vec::new();
        for (flag, code) in mods {
            if flags & flag != 0 {
                self.post_key(code, true, flag);
                pressed.push((flag, code));
            }
        }
        self.post_key(keycode, true, flags);
        self.post_key(keycode, false, flags);
        for (flag, code) in pressed.into_iter().rev() {
            self.post_key(code, false, flag);
        }
    }

    fn clamp(&self, p: CGPoint) -> CGPoint {
        let min_x = self.bounds.origin.x;
        let min_y = self.bounds.origin.y;
        let max_x = (min_x + self.bounds.size.width - 1.0).max(min_x);
        let max_y = (min_y + self.bounds.size.height - 1.0).max(min_y);
        CGPoint {
            x: p.x.clamp(min_x, max_x),
            y: p.y.clamp(min_y, max_y),
        }
    }
}

impl Drop for MacInjector {
    fn drop(&mut self) {
        if !self.source.is_null() {
            unsafe { CFRelease(self.source as *const c_void) };
        }
    }
}

impl Injector for MacInjector {
    fn capabilities(&self) -> u32 {
        // 后端能力；「增强手势」（bit5）最终还要看自动化授权，由 perms::gate 裁剪。
        cap::KEYBOARD
            | cap::TEXT
            | cap::GESTURES
            | cap::ZOOM
            | cap::EDGE_GESTURES
            | cap::SYSTEM_GESTURES
    }

    fn screen_size(&self) -> (u32, u32) {
        (
            self.bounds.size.width.max(0.0) as u32,
            self.bounds.size.height.max(0.0) as u32,
        )
    }

    fn move_by(&mut self, dx: i32, dy: i32) {
        if dx == 0 && dy == 0 {
            return;
        }
        let next = self.clamp(CGPoint {
            x: self.pos.x + dx as f64,
            y: self.pos.y + dy as f64,
        });
        let (event_type, button) = if self.left_down {
            (K_CG_EVENT_LEFT_MOUSE_DRAGGED, BTN_LEFT)
        } else if self.right_down {
            (K_CG_EVENT_RIGHT_MOUSE_DRAGGED, BTN_RIGHT)
        } else if self.other_down {
            (K_CG_EVENT_OTHER_MOUSE_DRAGGED, BTN_OTHER)
        } else {
            (K_CG_EVENT_MOUSE_MOVED, BTN_LEFT)
        };
        unsafe { self.post_mouse(event_type, button, next) };
        self.pos = next;
    }

    fn button(&mut self, button: u8, pressed: bool) {
        let (down_type, up_type, cg_button) = match button {
            0 => (K_CG_EVENT_LEFT_MOUSE_DOWN, K_CG_EVENT_LEFT_MOUSE_UP, BTN_LEFT),
            1 => (
                K_CG_EVENT_RIGHT_MOUSE_DOWN,
                K_CG_EVENT_RIGHT_MOUSE_UP,
                BTN_RIGHT,
            ),
            _ => (
                K_CG_EVENT_OTHER_MOUSE_DOWN,
                K_CG_EVENT_OTHER_MOUSE_UP,
                BTN_OTHER,
            ),
        };
        match button {
            0 => self.left_down = pressed,
            1 => self.right_down = pressed,
            _ => self.other_down = pressed,
        }
        let event_type = if pressed { down_type } else { up_type };
        unsafe { self.post_mouse(event_type, cg_button, self.pos) };
    }

    fn scroll(&mut self, dx: i32, dy: i32) {
        if dx == 0 && dy == 0 {
            return;
        }
        // Protocol: dy > 0 = scroll down. CG: wheel1 > 0 = scroll up.
        unsafe {
            let ev = CGEventCreateScrollWheelEvent2(
                self.source,
                K_CG_SCROLL_EVENT_UNIT_LINE,
                2,
                -dy,
                dx,
                0,
            );
            if !ev.is_null() {
                CGEventPost(K_CG_HID_EVENT_TAP, ev);
                CFRelease(ev as *const c_void);
            }
        }
    }

    fn key(&mut self, usage: u16, pressed: bool, modifiers: u8) {
        eprintln!("[tm-agent] key usage=0x{usage:02x} pressed={pressed} mods=0b{modifiers:04b}");
        let Some(code) = hid_keycode(usage) else {
            eprintln!("[tm-agent] 不支持的 HID usage 0x{usage:02x}");
            return;
        };
        let flags = if modifiers & 0b0001 != 0 { FLAG_CONTROL } else { 0 }
            | if modifiers & 0b0010 != 0 { FLAG_SHIFT } else { 0 }
            | if modifiers & 0b0100 != 0 { FLAG_ALTERNATE } else { 0 }
            | if modifiers & 0b1000 != 0 { FLAG_COMMAND } else { 0 };
        if flags == 0 {
            self.post_key(code, pressed, 0);
        } else if pressed {
            // 按下时物理按下修饰键；抬起时先抬目标键再抬修饰键。
            self.combo(code, flags);
        }
    }


    fn gesture(&mut self, kind: u8) {
        match kind {
            1 => {
                // 直接打开 Mission Control，避免依赖用户的快捷键设置
                let _ = std::process::Command::new("open")
                    .args(["-a", "Mission Control"])
                    .status();
            }
            2 => run_shortcut(
                "tell application \"System Events\" to key code 125 using control down",
            ),
            3 => run_shortcut(
                "tell application \"System Events\" to key code 123 using control down",
            ),
            4 => run_shortcut(
                "tell application \"System Events\" to key code 124 using control down",
            ),
            5 => run_shortcut("tell application \"System Events\" to key code 118"), // F4
            6 => run_shortcut("tell application \"System Events\" to key code 103"), // F11
            7 => {
                // 通知中心：等价于双指从右边缘内滑的系统手势（点击菜单栏时钟）。
                // macOS 26 上 `open -b com.apple.notificationcenterui` 不显示面板，
                // 只能走 AX；找不到时钟时再退回 open。
                if press_notification_center_clock() {
                    eprintln!("[tm-agent] 通知中心：已点击菜单栏时钟");
                } else {
                    eprintln!("[tm-agent] 通知中心：菜单栏时钟不可用，退回 open -b");
                    let _ = std::process::Command::new("open")
                        .args(["-b", "com.apple.notificationcenterui"])
                        .status();
                }
            }
            _ => {}
        }
    }

    fn zoom(&mut self, delta: i32) {
        if delta == 0 {
            return;
        }
        // 应用级缩放快捷键（⌘+ / ⌘-）。直接发 CGEvent 即可，
        // 不需要「自动化」授权（对应 docs/onboarding.md 的能力表）。
        let times = delta.unsigned_abs().clamp(1, 5);
        let (keycode, flags) = if delta > 0 {
            // ⌘⇧= 等价于 ⌘+
            (0x18u16, FLAG_COMMAND | FLAG_SHIFT)
        } else {
            (0x1Bu16, FLAG_COMMAND) // ⌘-
        };
        for _ in 0..times {
            self.combo(keycode, flags);
        }
    }

    fn text(&mut self, text: &str) {
        if text.is_empty() {
            return;
        }
        // 直接用 Unicode 字符串插入，绕过输入法与键盘布局。
        let units: Vec<u16> = text.encode_utf16().collect();
        unsafe {
            for down in [true, false] {
                let ev = CGEventCreateKeyboardEvent(self.source, 0, down);
                if ev.is_null() {
                    continue;
                }
                CGEventKeyboardSetUnicodeString(ev, units.len(), units.as_ptr());
                CGEventPost(K_CG_HID_EVENT_TAP, ev);
                CFRelease(ev as *const c_void);
            }
        }
    }
}

/// HID keyboard usage (page 0x07) → macOS virtual key code (ANSI).
fn hid_keycode(usage: u16) -> Option<u16> {
    let code = match usage {
        0x04 => 0x00, // A
        0x05 => 0x0B, // B
        0x06 => 0x08, // C
        0x07 => 0x02, // D
        0x08 => 0x0E, // E
        0x09 => 0x03, // F
        0x0A => 0x05, // G
        0x0B => 0x04, // H
        0x0C => 0x22, // I
        0x0D => 0x26, // J
        0x0E => 0x28, // K
        0x0F => 0x25, // L
        0x10 => 0x2E, // M
        0x11 => 0x2D, // N
        0x12 => 0x1F, // O
        0x13 => 0x23, // P
        0x14 => 0x0C, // Q
        0x15 => 0x0F, // R
        0x16 => 0x01, // S
        0x17 => 0x11, // T
        0x18 => 0x20, // U
        0x19 => 0x09, // V
        0x1A => 0x0D, // W
        0x1B => 0x07, // X
        0x1C => 0x10, // Y
        0x1D => 0x06, // Z
        0x1E => 0x12, // 1
        0x1F => 0x13, // 2
        0x20 => 0x14, // 3
        0x21 => 0x15, // 4
        0x22 => 0x17, // 5
        0x23 => 0x16, // 6
        0x24 => 0x1A, // 7
        0x25 => 0x1C, // 8
        0x26 => 0x19, // 9
        0x27 => 0x1D, // 0
        0x28 => 0x24, // Return
        0x29 => 0x35, // Escape
        0x2A => 0x33, // Delete (backspace)
        0x2B => 0x30, // Tab
        0x2C => 0x31, // Space
        0x2D => 0x1B, // -
        0x2E => 0x18, // =
        0x2F => 0x21, // [
        0x30 => 0x1E, // ]
        0x31 => 0x2A, // backslash
        0x33 => 0x29, // ;
        0x34 => 0x27, // '
        0x35 => 0x32, // `
        0x36 => 0x2B, // ,
        0x37 => 0x2F, // .
        0x38 => 0x2C, // /
        0x39 => 0x39, // CapsLock
        0x3A => 0x7A, // F1
        0x3B => 0x78, // F2
        0x3C => 0x63, // F3
        0x3D => 0x76, // F4
        0x3E => 0x60, // F5
        0x3F => 0x61, // F6
        0x40 => 0x62, // F7
        0x41 => 0x64, // F8
        0x42 => 0x65, // F9
        0x43 => 0x6D, // F10
        0x44 => 0x67, // F11
        0x45 => 0x6F, // F12
        0x49 => 0x72, // Insert/Help
        0x4A => 0x73, // Home
        0x4B => 0x74, // PageUp
        0x4C => 0x75, // ForwardDelete
        0x4D => 0x77, // End
        0x4E => 0x79, // PageDown
        0x4F => 0x7C, // Right
        0x50 => 0x7B, // Left
        0x51 => 0x7D, // Down
        0x52 => 0x7E, // Up
        0xE0 => 0x3B, // LeftCtrl
        0xE1 => 0x38, // LeftShift
        0xE2 => 0x3A, // LeftAlt
        0xE3 => 0x37, // LeftCmd
        0xE4 => 0x3E, // RightCtrl
        0xE5 => 0x3C, // RightShift
        0xE6 => 0x3D, // RightAlt
        0xE7 => 0x36, // RightCmd
        _ => return None,
    };
    Some(code)
}

/// 用 System Events 发送系统快捷键。
///
/// 直接 CGEvent 设 flags 不足以触发 WindowServer 的全局热键，必须经
/// System Events（首次会请求「自动化」权限）。
fn run_shortcut(script: &str) {
    match std::process::Command::new("osascript")
        .arg("-e")
        .arg(script)
        .output()
    {
        Ok(out) if out.status.success() => {}
        Ok(out) => {
            let stderr = String::from_utf8_lossy(&out.stderr);
            if stderr.contains("-1743") {
                eprintln!(
                    "{}",
                    concat!(
                        "[tm-agent] 系统手势被拒绝：未获得「自动化」权限。\n",
                        "请到 系统设置 → 隐私与安全性 → 自动化 中勾选 TouchMouse / System Events。"
                    )
                );
            } else {
                eprintln!("[tm-agent] 快捷键失败：{}", stderr.trim());
            }
        }
        Err(e) => eprintln!("[tm-agent] osascript 启动失败：{e}"),
    }
}
