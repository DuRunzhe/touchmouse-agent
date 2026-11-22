//! Linux input injection.
//!
//! Two backends, picked at runtime:
//! - **X11 / XWayland**: `XTest` via `dlopen` (no link-time dependency on
//!   libXtst, so the binary builds on minimal systems and runs on Wayland-only
//!   hosts).
//! - **Wayland / headless**: virtual devices created through `/dev/uinput`,
//!   which libinput treats as a real mouse and keyboard.
//!
//! `XDG_SESSION_TYPE` / `WAYLAND_DISPLAY` / `DISPLAY` decide what to try first.

use std::ffi::{c_char, c_int, c_ulong, c_void, CString};
use std::fs::{File, OpenOptions};
use std::io::Write;
use std::os::unix::io::AsRawFd;

use super::{cap, Injector};
use crate::keymap;

const RTLD_LAZY: c_int = 0x0001;

extern "C" {
    fn dlopen(filename: *const c_char, flag: c_int) -> *mut c_void;
    fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
    fn ioctl(fd: c_int, request: c_ulong, ...) -> c_int;
}

fn cstr(s: &str) -> CString {
    CString::new(s).unwrap_or_default()
}

// ---------------------------------------------------------------------------
// X11 / XTest through dlopen
// ---------------------------------------------------------------------------

type XOpenDisplayFn = unsafe extern "C" fn(*const c_char) -> *mut c_void;
type XCloseDisplayFn = unsafe extern "C" fn(*mut c_void) -> c_int;
type XFlushFn = unsafe extern "C" fn(*mut c_void) -> c_int;
type XDefaultScreenFn = unsafe extern "C" fn(*mut c_void) -> c_int;
type XDisplaySizeFn = unsafe extern "C" fn(*mut c_void, c_int) -> c_int;
type XKeysymToKeycodeFn = unsafe extern "C" fn(*mut c_void, c_ulong) -> u8;
type XTestMotionFn = unsafe extern "C" fn(*mut c_void, c_int, c_int, c_ulong) -> c_int;
type XTestButtonFn = unsafe extern "C" fn(*mut c_void, u32, c_int, c_ulong) -> c_int;
type XTestKeyFn = unsafe extern "C" fn(*mut c_void, u32, c_int, c_ulong) -> c_int;

struct X11Api {
    open: XOpenDisplayFn,
    close: XCloseDisplayFn,
    flush: XFlushFn,
    default_screen: XDefaultScreenFn,
    width: XDisplaySizeFn,
    height: XDisplaySizeFn,
    keysym_to_keycode: XKeysymToKeycodeFn,
    rel_motion: XTestMotionFn,
    button: XTestButtonFn,
    key: XTestKeyFn,
}

unsafe fn sym<T>(lib: *mut c_void, name: &str) -> Option<T> {
    if lib.is_null() {
        return None;
    }
    let ptr = dlsym(lib, cstr(name).as_ptr());
    if ptr.is_null() {
        None
    } else {
        Some(std::mem::transmute_copy(&ptr))
    }
}

fn load_x11() -> Option<X11Api> {
    unsafe {
        let x11 = dlopen(cstr("libX11.so.6").as_ptr(), RTLD_LAZY);
        let xtst = dlopen(cstr("libXtst.so.6").as_ptr(), RTLD_LAZY);
        if x11.is_null() || xtst.is_null() {
            return None;
        }
        Some(X11Api {
            open: sym(x11, "XOpenDisplay")?,
            close: sym(x11, "XCloseDisplay")?,
            flush: sym(x11, "XFlush")?,
            default_screen: sym(x11, "XDefaultScreen")?,
            width: sym(x11, "XDisplayWidth")?,
            height: sym(x11, "XDisplayHeight")?,
            keysym_to_keycode: sym(x11, "XKeysymToKeycode")?,
            rel_motion: sym(xtst, "XTestFakeRelativeMotionEvent")?,
            button: sym(xtst, "XTestFakeButtonEvent")?,
            key: sym(xtst, "XTestFakeKeyEvent")?,
        })
    }
}

struct X11Injector {
    api: X11Api,
    dpy: *mut c_void,
    screen: c_int,
    mods: u8,
}

unsafe impl Send for X11Injector {}

impl X11Injector {
    fn new() -> Result<Self, String> {
        let api = load_x11().ok_or("找不到 libX11/libXtst（非 X11 环境）")?;
        let dpy = unsafe { (api.open)(std::ptr::null()) };
        if dpy.is_null() {
            return Err("XOpenDisplay 失败（DISPLAY 未设置或无访问权限）".into());
        }
        let screen = unsafe { (api.default_screen)(dpy) };
        Ok(Self {
            api,
            dpy,
            screen,
            mods: 0,
        })
    }

    fn flush(&self) {
        unsafe { (self.api.flush)(self.dpy) };
    }

    fn keycode(&self, usage: u16) -> Option<u32> {
        let sym = keymap::x11_keysym(usage)?;
        let code = unsafe { (self.api.keysym_to_keycode)(self.dpy, sym as c_ulong) };
        if code == 0 {
            None
        } else {
            Some(code as u32)
        }
    }

    fn tap_keycode(&self, code: u32, pressed: bool) {
        unsafe {
            (self.api.key)(self.dpy, code, pressed as c_int, 0);
        }
    }

    fn press_sym(&self, sym: u64, down: bool) {
        let code = unsafe { (self.api.keysym_to_keycode)(self.dpy, sym as c_ulong) };
        if code != 0 {
            self.tap_keycode(code as u32, down);
        }
    }

    fn combo(&mut self, mods: &[u64], key: u64) {
        for m in mods {
            self.press_sym(*m, true);
        }
        self.press_sym(key, true);
        self.press_sym(key, false);
        for m in mods.iter().rev() {
            self.press_sym(*m, false);
        }
        self.flush();
    }

    fn sync_mods(&mut self, mods: u8) {
        for (bit, keysym) in keymap::X11_MODIFIERS {
            let want = mods & bit != 0;
            let have = self.mods & bit != 0;
            if want == have {
                continue;
            }
            let code = unsafe { (self.api.keysym_to_keycode)(self.dpy, keysym as c_ulong) };
            if code != 0 {
                self.tap_keycode(code as u32, want);
            }
        }
        self.mods = mods;
    }
}

impl Drop for X11Injector {
    fn drop(&mut self) {
        if !self.dpy.is_null() {
            unsafe { (self.api.close)(self.dpy) };
        }
    }
}

impl Injector for X11Injector {
    fn capabilities(&self) -> u32 {
        // X11 的按键 / 手势都是直接 XTest 合成，不需要额外授权。
        cap::KEYBOARD | cap::TEXT | cap::GESTURES | cap::ZOOM | cap::SYSTEM_GESTURES
    }

    fn screen_size(&self) -> (u32, u32) {
        let w = unsafe { (self.api.width)(self.dpy, self.screen) }.max(0);
        let h = unsafe { (self.api.height)(self.dpy, self.screen) }.max(0);
        (w as u32, h as u32)
    }

    fn move_by(&mut self, dx: i32, dy: i32) {
        if dx == 0 && dy == 0 {
            return;
        }
        unsafe {
            (self.api.rel_motion)(self.dpy, dx, dy, 0);
        }
        self.flush();
    }

    fn button(&mut self, button: u8, pressed: bool) {
        // X11: 1 = left, 2 = middle, 3 = right
        let code = match button {
            0 => 1,
            1 => 3,
            _ => 2,
        };
        unsafe {
            (self.api.button)(self.dpy, code, pressed as c_int, 0);
        }
        self.flush();
    }

    fn scroll(&mut self, dx: i32, dy: i32) {
        // X11 滚轮用按键模拟：4/5 垂直，6/7 水平。
        let vertical = if dy > 0 { 5 } else { 4 };
        let horizontal = if dx > 0 { 7 } else { 6 };
        for _ in 0..dy.unsigned_abs().min(20) {
            unsafe {
                (self.api.button)(self.dpy, vertical, 1, 0);
                (self.api.button)(self.dpy, vertical, 0, 0);
            }
        }
        for _ in 0..dx.unsigned_abs().min(20) {
            unsafe {
                (self.api.button)(self.dpy, horizontal, 1, 0);
                (self.api.button)(self.dpy, horizontal, 0, 0);
            }
        }
        self.flush();
    }

    fn gesture(&mut self, kind: u8) {
        // 以 GNOME/XFCE 常见快捷键为准，其他桌面可在文档里替换。
        match kind {
            1 => {
                self.press_sym(0xffeb, true); // Super：活动总览
                self.press_sym(0xffeb, false);
                self.flush();
            }
            2 => self.combo(&[0xffe3, 0xffe9], 0x64), // Ctrl+Alt+D
            3 => self.combo(&[0xffe3, 0xffe9], 0xff51), // Ctrl+Alt+Left
            4 => self.combo(&[0xffe3, 0xffe9], 0xff53), // Ctrl+Alt+Right
            5 => self.combo(&[0xffeb], 0x61),          // Super+A：应用列表
            6 => self.combo(&[0xffeb], 0x64),          // Super+D：显示桌面
            _ => {}
        }
    }

    fn zoom(&mut self, delta: i32) {
        if delta == 0 {
            return;
        }
        let button = if delta > 0 { 4 } else { 5 };
        self.press_sym(0xffe3, true); // Control
        for _ in 0..delta.unsigned_abs().clamp(1, 10) {
            unsafe {
                (self.api.button)(self.dpy, button, 1, 0);
                (self.api.button)(self.dpy, button, 0, 0);
            }
        }
        self.press_sym(0xffe3, false);
        self.flush();
    }

    fn key(&mut self, usage: u16, pressed: bool, modifiers: u8) {
        self.sync_mods(modifiers);
        if let Some(code) = self.keycode(usage) {
            self.tap_keycode(code, pressed);
        }
        self.flush();
    }

    fn text(&mut self, text: &str) {
        for ch in text.chars() {
            let Some((usage, shift)) = keymap::char_to_hid(ch) else {
                continue;
            };
            let Some(code) = self.keycode(usage) else {
                continue;
            };
            let shift_code = self.keycode(0xE1);
            if shift {
                if let Some(sc) = shift_code {
                    self.tap_keycode(sc, true);
                }
            }
            self.tap_keycode(code, true);
            self.tap_keycode(code, false);
            if shift {
                if let Some(sc) = shift_code {
                    self.tap_keycode(sc, false);
                }
            }
        }
        self.flush();
    }
}

// ---------------------------------------------------------------------------
// uinput virtual devices
// ---------------------------------------------------------------------------

const EV_SYN: u16 = 0x00;
const EV_KEY: u16 = 0x01;
const EV_REL: u16 = 0x02;

const REL_X: u16 = 0x00;
const REL_Y: u16 = 0x01;
const REL_HWHEEL: u16 = 0x06;
const REL_WHEEL: u16 = 0x08;

const BTN_LEFT: u16 = 0x110;
const BTN_RIGHT: u16 = 0x111;
const BTN_MIDDLE: u16 = 0x112;

const UI_DEV_CREATE: c_ulong = 0x5501;
const UI_DEV_DESTROY: c_ulong = 0x5502;
const UI_DEV_SETUP: c_ulong = 0x405c_5503; // _IOW('U', 3, struct uinput_setup)

const UI_SET_EVBIT: c_ulong = 0x4004_5564;
const UI_SET_KEYBIT: c_ulong = 0x4004_5565;
const UI_SET_RELBIT: c_ulong = 0x4004_5566;

#[repr(C)]
struct InputId {
    bustype: u16,
    vendor: u16,
    product: u16,
    version: u16,
}

#[repr(C)]
struct UinputSetup {
    id: InputId,
    name: [u8; 80],
    ff_effects_max: u32,
}

fn open_uinput() -> Result<File, String> {
    OpenOptions::new()
        .write(true)
        .open("/dev/uinput")
        .map_err(|e| format!("/dev/uinput 打不开：{e}"))
}

fn create_device(file: &File, name: &str, keys: &[u16], rels: &[u16]) -> Result<(), String> {
    let fd = file.as_raw_fd();
    unsafe {
        for ev in [EV_KEY, EV_REL, EV_SYN] {
            if ioctl(fd, UI_SET_EVBIT, ev as c_ulong) < 0 {
                return Err(format!(
                    "UI_SET_EVBIT({ev}) 失败：{}",
                    std::io::Error::last_os_error()
                ));
            }
        }
        for key in keys {
            if ioctl(fd, UI_SET_KEYBIT, *key as c_ulong) < 0 {
                return Err(format!(
                    "UI_SET_KEYBIT({key}) 失败：{}",
                    std::io::Error::last_os_error()
                ));
            }
        }
        for rel in rels {
            if ioctl(fd, UI_SET_RELBIT, *rel as c_ulong) < 0 {
                return Err(format!(
                    "UI_SET_RELBIT({rel}) 失败：{}",
                    std::io::Error::last_os_error()
                ));
            }
        }

        let mut setup = UinputSetup {
            id: InputId {
                bustype: 0x03, // BUS_USB
                vendor: 0x1234,
                product: 0x5678,
                version: 1,
            },
            name: [0u8; 80],
            ff_effects_max: 0,
        };
        let bytes = name.as_bytes();
        let n = bytes.len().min(79);
        setup.name[..n].copy_from_slice(&bytes[..n]);

        if ioctl(fd, UI_DEV_SETUP, &setup as *const UinputSetup) < 0 {
            return Err(format!(
                "UI_DEV_SETUP 失败：{}",
                std::io::Error::last_os_error()
            ));
        }
        if ioctl(fd, UI_DEV_CREATE) < 0 {
            return Err(format!(
                "UI_DEV_CREATE 失败：{}（内核 uinput 模块是否加载？）",
                std::io::Error::last_os_error()
            ));
        }
    }
    Ok(())
}

struct UinputPointer {
    file: File,
}

impl UinputPointer {
    fn new() -> Result<Self, String> {
        let file = open_uinput()?;
        create_device(
            &file,
            "TouchMouse Virtual Pointer",
            &[BTN_LEFT, BTN_RIGHT, BTN_MIDDLE],
            &[REL_X, REL_Y, REL_WHEEL, REL_HWHEEL],
        )?;
        Ok(Self { file })
    }

    fn emit(&mut self, kind: u16, code: u16, value: i32) {
        let mut buf = [0u8; 24];
        buf[16..18].copy_from_slice(&kind.to_ne_bytes());
        buf[18..20].copy_from_slice(&code.to_ne_bytes());
        buf[20..24].copy_from_slice(&value.to_ne_bytes());
        let _ = self.file.write_all(&buf);
    }

    fn sync(&mut self) {
        self.emit(EV_SYN, 0, 0);
    }
}

impl Drop for UinputPointer {
    fn drop(&mut self) {
        unsafe {
            ioctl(self.file.as_raw_fd(), UI_DEV_DESTROY);
        }
    }
}

struct UinputKeyboard {
    file: File,
    mods: u8,
}

impl UinputKeyboard {
    fn new() -> Result<Self, String> {
        let file = open_uinput()?;
        let mut keys = Vec::new();
        for usage in (0x04u16..=0x52).chain(0xE0..=0xE7) {
            if let Some(code) = keymap::linux_keycode(usage) {
                keys.push(code);
            }
        }
        create_device(&file, "TouchMouse Virtual Keyboard", &keys, &[])?;
        Ok(Self { file, mods: 0 })
    }

    fn emit(&mut self, kind: u16, code: u16, value: i32) {
        let mut buf = [0u8; 24];
        buf[16..18].copy_from_slice(&kind.to_ne_bytes());
        buf[18..20].copy_from_slice(&code.to_ne_bytes());
        buf[20..24].copy_from_slice(&value.to_ne_bytes());
        let _ = self.file.write_all(&buf);
    }

    fn sync(&mut self) {
        self.emit(EV_SYN, 0, 0);
    }

    fn sync_mods(&mut self, mods: u8) {
        for (bit, code) in keymap::LINUX_MODIFIERS {
            let want = mods & bit != 0;
            let have = self.mods & bit != 0;
            if want != have {
                self.emit(EV_KEY, code, want as i32);
            }
        }
        self.mods = mods;
    }

    fn tap(&mut self, code: u16) {
        self.emit(EV_KEY, code, 1);
        self.emit(EV_KEY, code, 0);
    }

    fn combo(&mut self, mods: &[u16], key: u16) {
        for m in mods {
            self.emit(EV_KEY, *m, 1);
        }
        self.tap(key);
        for m in mods.iter().rev() {
            self.emit(EV_KEY, *m, 0);
        }
        self.sync();
    }
}

impl Drop for UinputKeyboard {
    fn drop(&mut self) {
        unsafe {
            ioctl(self.file.as_raw_fd(), UI_DEV_DESTROY);
        }
    }
}

struct UinputInjector {
    pointer: UinputPointer,
    keyboard: Option<UinputKeyboard>,
}

impl Injector for UinputInjector {
    fn capabilities(&self) -> u32 {
        // 键盘设备创建失败时，键盘 / 文本 / 手势都不可用；指针与滚动不受影响。
        if self.keyboard.is_some() {
            cap::KEYBOARD | cap::TEXT | cap::GESTURES | cap::ZOOM | cap::SYSTEM_GESTURES
        } else {
            // 缩放靠 Ctrl+滚轮，没有键盘设备时也不可用；指针/点击/滚动始终可用。
            0
        }
    }

    fn screen_size(&self) -> (u32, u32) {
        // Wayland 下拿不到分辨率；相对移动不需要它。
        (0, 0)
    }

    fn move_by(&mut self, dx: i32, dy: i32) {
        if dx == 0 && dy == 0 {
            return;
        }
        self.pointer.emit(EV_REL, REL_X, dx);
        self.pointer.emit(EV_REL, REL_Y, dy);
        self.pointer.sync();
    }

    fn button(&mut self, button: u8, pressed: bool) {
        let code = match button {
            0 => BTN_LEFT,
            1 => BTN_RIGHT,
            _ => BTN_MIDDLE,
        };
        self.pointer.emit(EV_KEY, code, pressed as i32);
        self.pointer.sync();
    }

    fn scroll(&mut self, dx: i32, dy: i32) {
        if dy != 0 {
            // 协议：dy > 0 = 向下滚；uinput REL_WHEEL 正值 = 向上。
            self.pointer.emit(EV_REL, REL_WHEEL, -dy);
        }
        if dx != 0 {
            self.pointer.emit(EV_REL, REL_HWHEEL, dx);
        }
        self.pointer.sync();
    }

    fn gesture(&mut self, kind: u8) {
        const META: u16 = 125;
        const CTRL: u16 = 29;
        const ALT: u16 = 56;
        const KEY_A: u16 = 30;
        const KEY_D: u16 = 32;
        const KEY_LEFT: u16 = 105;
        const KEY_RIGHT: u16 = 106;
        let Some(keyboard) = self.keyboard.as_mut() else {
            return;
        };
        match kind {
            1 => keyboard.tap(META),
            2 => keyboard.combo(&[CTRL, ALT], KEY_D),
            3 => keyboard.combo(&[CTRL, ALT], KEY_LEFT),
            4 => keyboard.combo(&[CTRL, ALT], KEY_RIGHT),
            5 => keyboard.combo(&[META], KEY_A),
            6 => keyboard.combo(&[META], KEY_D),
            _ => {}
        }
    }

    fn zoom(&mut self, delta: i32) {
        if delta == 0 {
            return;
        }
        const CTRL: u16 = 29;
        if let Some(keyboard) = self.keyboard.as_mut() {
            keyboard.emit(EV_KEY, CTRL, 1);
            keyboard.sync();
        }
        self.pointer.emit(EV_REL, REL_WHEEL, delta.signum());
        self.pointer.sync();
        if let Some(keyboard) = self.keyboard.as_mut() {
            keyboard.emit(EV_KEY, CTRL, 0);
            keyboard.sync();
        }
    }

    fn key(&mut self, usage: u16, pressed: bool, modifiers: u8) {
        let Some(keyboard) = self.keyboard.as_mut() else {
            return;
        };
        keyboard.sync_mods(modifiers);
        if let Some(code) = keymap::linux_keycode(usage) {
            keyboard.emit(EV_KEY, code, pressed as i32);
            keyboard.sync();
        }
    }

    fn text(&mut self, text: &str) {
        let Some(keyboard) = self.keyboard.as_mut() else {
            return;
        };
        for ch in text.chars() {
            let Some((usage, shift)) = keymap::char_to_hid(ch) else {
                continue;
            };
            let Some(code) = keymap::linux_keycode(usage) else {
                continue;
            };
            if shift {
                keyboard.emit(EV_KEY, 42, 1); // KEY_LEFTSHIFT
            }
            keyboard.tap(code);
            if shift {
                keyboard.emit(EV_KEY, 42, 0);
            }
        }
        keyboard.sync();
    }
}

// ---------------------------------------------------------------------------

pub fn create() -> Result<Box<dyn Injector>, String> {
    let session = std::env::var("XDG_SESSION_TYPE")
        .unwrap_or_default()
        .to_lowercase();
    let wayland = std::env::var_os("WAYLAND_DISPLAY").is_some() || session == "wayland";
    let x11 = !wayland && std::env::var_os("DISPLAY").is_some();

    if x11 {
        match X11Injector::new() {
            Ok(injector) => {
                println!("[tm-agent] 注入后端：X11 (XTest)");
                return Ok(Box::new(injector));
            }
            Err(e) => eprintln!("[tm-agent] X11 后端不可用：{e}，尝试 uinput"),
        }
    }

    match UinputPointer::new() {
        Ok(pointer) => {
            let keyboard = match UinputKeyboard::new() {
                Ok(k) => Some(k),
                Err(e) => {
                    eprintln!("[tm-agent] 键盘设备创建失败（鼠标仍可用）：{e}");
                    None
                }
            };
            println!(
                "[tm-agent] 注入后端：uinput 虚拟设备（键盘{}）",
                if keyboard.is_some() { "可用" } else { "不可用" }
            );
            Ok(Box::new(UinputInjector { pointer, keyboard }))
        }
        Err(e) => Err(format!(
            "{e}\nWayland 需要 /dev/uinput 写权限（键盘 / 手势也会随之受限）。\n\
             安装 udev 规则：\n{}",
            crate::perms::UINPUT_UDEV_COMMAND
        )),
    }
}
