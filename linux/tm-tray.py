#!/usr/bin/env python3
"""TouchMouse 托盘（Linux）。

自动适配两种托盘协议：
- 优先 StatusNotifierItem / AppIndicator（GNOME + AppIndicator 扩展、KDE、Ubuntu 默认）
- 回退 XEmbed 系统托盘（XFCE / MATE / Cinnamon）

功能与 macOS 菜单栏一致：连接状态、配对二维码、配对码、打开面板、重启 Agent、退出。
Wayland 且 /dev/uinput 不可写时，配对窗口切换为授权引导（udev 命令 + 复制按钮），
不再展示二维码/配对码；获得权限后下一次轮询自动恢复。

用法：
    tm-tray.py             # 常驻托盘
    tm-tray.py --show-qr   # 启动并直接打开配对窗口（受限时为授权引导）
"""

import json
import os
import signal
import subprocess
import sys
import tempfile
import urllib.request

import gi

gi.require_version("Gtk", "3.0")
gi.require_version("Gdk", "3.0")
from gi.repository import Gdk, GdkPixbuf, GLib, Gtk  # noqa: E402

STATUS = os.path.expanduser("~/.touchmouse/status.json")
PANEL_URL = "http://127.0.0.1:47655"
QR_URL = PANEL_URL + "/qr.bmp"
CACHE_DIR = os.path.expanduser("~/.cache/touchmouse")

UINPUT_DEVICE = "/dev/uinput"
# 与 docs/linux.md 保持一致，复制按钮会原样复制整段。
UINPUT_COMMAND = """echo 'KERNEL=="uinput", GROUP="input", MODE="0660", OPTIONS+="static_node=uinput"' | sudo tee /etc/udev/rules.d/60-touchmouse-uinput.rules
sudo udevadm control --reload && sudo udevadm trigger
sudo modprobe uinput
sudo usermod -aG input "$USER"      # 重新登录生效"""
GUIDE_STEPS = (
    "<b>1.</b> 打开终端，粘贴并执行下面这段命令。\n"
    "<b>2.</b> 注销并重新登录，让 input 组权限生效。\n"
    "<b>3.</b> 回到托盘，权限状态会自动更新。"
)

APP_ID = "touchmouse"
ICON_CANDIDATES = ("input-mouse", "input-mouse-symbolic", "video-display", "computer")

_UNSET = object()


def load_status():
    try:
        with open(STATUS, encoding="utf-8") as handle:
            return json.load(handle)
    except Exception:
        return None


def pid_alive(pid):
    try:
        os.kill(int(pid), 0)
        return True
    except Exception:
        return False


def run_quiet(args):
    try:
        subprocess.Popen(args, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    except Exception:
        pass


def detect_session():
    """返回 wayland / x11 / unknown。X11 需要 DISPLAY，Wayland 看会话或 WAYLAND_DISPLAY。"""
    session = os.environ.get("XDG_SESSION_TYPE", "").lower()
    if session == "wayland" or os.environ.get("WAYLAND_DISPLAY"):
        return "wayland"
    if os.environ.get("DISPLAY"):
        return "x11"
    return "unknown"


def uinput_writable():
    """实际打开 /dev/uinput 判断写权限。

    os.access 对组权限/euid 的判断不可靠，必须真正 open 一次；不会创建设备。
    """
    try:
        handle = os.open(UINPUT_DEVICE, os.O_WRONLY)
    except OSError:
        return False
    try:
        os.close(handle)
    except OSError:
        pass
    return True


def guide_required(session, uinput_ok):
    """只有 Wayland 且 /dev/uinput 不可写时才需要授权引导；X11 无需授权。"""
    return session == "wayland" and not uinput_ok


def permission_state():
    session = detect_session()
    uinput_ok = uinput_writable()
    return {
        "session": session,
        "uinput": uinput_ok,
        "restricted": guide_required(session, uinput_ok),
    }


def status_permissions(status):
    """读取 Agent 新 schema 的 permissions；旧版或未运行时返回空 dict。"""
    permissions = (status or {}).get("permissions")
    return permissions if isinstance(permissions, dict) else {}


def backend_name(session, permissions):
    """注入后端展示名：优先 permissions.platform，缺失时用本地会话兜底。"""
    platform = permissions.get("platform")
    if platform == "x11":
        return "XTest"
    if platform == "wayland":
        return "uinput"
    if platform == "other" and permissions.get("uinput") is True:
        return "uinput"
    if session == "x11":
        return "XTest"
    if session == "wayland":
        return "uinput"
    return "未知"


def sni_host_available():
    """会话总线上是否存在 StatusNotifierWatcher（KDE / GNOME 扩展 / Ubuntu）。"""
    try:
        gi.require_version("Gio", "2.0")
        from gi.repository import Gio

        bus = Gio.bus_get_sync(Gio.BusType.SESSION, None)
        for name in ("org.kde.StatusNotifierWatcher", "org.freedesktop.StatusNotifierWatcher"):
            result = bus.call_sync(
                "org.freedesktop.DBus",
                "/org/freedesktop/DBus",
                "org.freedesktop.DBus",
                "NameHasOwner",
                GLib.Variant("(s)", (name,)),
                GLib.VariantType("(b)"),
                Gio.DBusCallFlags.NONE,
                1000,
                None,
            )
            if result.unpack()[0]:
                return True
    except Exception:
        pass
    return False


def app_indicator():
    """SNI 后端：需要库存在且桌面真的有 SNI 宿主。"""
    try:
        gi.require_version("AyatanaAppIndicator3", "0.1")
        from gi.repository import AyatanaAppIndicator3 as indicator  # noqa: F401
    except Exception:
        return None
    if not sni_host_available():
        return None
    return indicator


def pick_icon_theme_name(theme=None):
    theme = theme or Gtk.IconTheme.get_default()
    for name in ICON_CANDIDATES:
        if theme.has_icon(name):
            return name
    return "computer"


def load_qr_pixbuf(size=240):
    """从本地面板取二维码 BMP 并转成 pixbuf；失败返回 None。"""
    try:
        os.makedirs(CACHE_DIR, exist_ok=True)
        with urllib.request.urlopen(QR_URL, timeout=2) as response:
            data = response.read()
        path = os.path.join(CACHE_DIR, "qr.bmp")
        with open(path, "wb") as handle:
            handle.write(data)
        return GdkPixbuf.Pixbuf.new_from_file_at_scale(path, size, size, True)
    except Exception:
        return None


class PairWindow(Gtk.Window):
    """等价于 macOS 菜单栏里的弹出面板：二维码 + 配对码 + 状态。

    Wayland 且 /dev/uinput 不可写时切换为授权引导，不展示任何配对信息。
    """

    def __init__(self):
        super().__init__(title="TouchMouse 配对")
        self.set_default_size(360, 560)
        self.set_border_width(18)
        self.set_position(Gtk.WindowPosition.CENTER)
        # 关闭时只隐藏，托盘里还能再次打开。
        self.connect("delete-event", lambda window, _event: (window.hide(), True)[1])

        self.mode = None

        box = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=12)
        self.add(box)

        self.state_label = Gtk.Label(label="正在读取状态…")
        self.state_label.set_xalign(0)
        self.state_label.set_line_wrap(True)
        box.pack_start(self.state_label, False, False, 0)

        self.pair_box = self.build_pair_box()
        box.pack_start(self.pair_box, True, True, 0)

        self.guide_box = self.build_guide_box()
        box.pack_start(self.guide_box, True, True, 0)

        box.pack_start(Gtk.Separator(orientation=Gtk.Orientation.HORIZONTAL), False, False, 0)

        self.build_capabilities(box)

        self.show_all()
        self.refresh()

    def build_pair_box(self):
        box = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=12)

        self.qr_image = Gtk.Image()
        self.qr_image.set_size_request(240, 240)
        frame = Gtk.Frame()
        frame.add(self.qr_image)
        box.pack_start(frame, True, True, 0)

        self.addr_label = Gtk.Label(label="")
        self.addr_label.set_xalign(0)
        self.addr_label.set_selectable(True)
        box.pack_start(self.addr_label, False, False, 0)

        self.code_label = Gtk.Label()
        self.code_label.set_xalign(0)
        self.code_label.set_selectable(True)
        self.code_label.set_markup("<span size='x-large' weight='bold'>—</span>")
        box.pack_start(self.code_label, False, False, 0)

        hint = Gtk.Label(
            label="手机与电脑连同一个 Wi-Fi，打开 TouchMouse 扫描二维码，"
            "或选择设备后输入配对码。"
        )
        hint.set_xalign(0)
        hint.set_line_wrap(True)
        box.pack_start(hint, False, False, 0)
        return box

    def build_guide_box(self):
        box = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=10)

        reason = Gtk.Label()
        reason.set_xalign(0)
        reason.set_line_wrap(True)
        reason.set_markup(
            "当前是 <b>Wayland</b> 会话，TouchMouse 需要写入 "
            "<tt>/dev/uinput</tt> 才能注入指针、键盘与系统手势。现在没有写权限，"
            "这些能力暂时都不可用；修复后会自动恢复配对信息。"
        )
        box.pack_start(reason, False, False, 0)

        steps = Gtk.Label()
        steps.set_xalign(0)
        steps.set_line_wrap(True)
        steps.set_markup(GUIDE_STEPS)
        box.pack_start(steps, False, False, 0)

        self.command_view = Gtk.TextView()
        self.command_view.set_editable(False)
        self.command_view.set_cursor_visible(False)
        self.command_view.set_wrap_mode(Gtk.WrapMode.CHAR)
        self.command_view.set_monospace(True)
        self.command_view.set_left_margin(8)
        self.command_view.set_right_margin(8)
        self.command_view.set_top_margin(6)
        self.command_view.set_bottom_margin(6)
        self.command_view.get_buffer().set_text(UINPUT_COMMAND)

        scroll = Gtk.ScrolledWindow()
        scroll.set_policy(Gtk.PolicyType.NEVER, Gtk.PolicyType.AUTOMATIC)
        scroll.set_size_request(-1, 150)
        scroll.add(self.command_view)

        command_frame = Gtk.Frame()
        command_frame.set_shadow_type(Gtk.ShadowType.IN)
        command_frame.add(scroll)
        box.pack_start(command_frame, False, False, 0)

        row = Gtk.Box(orientation=Gtk.Orientation.HORIZONTAL, spacing=8)
        self.copy_button = Gtk.Button(label="复制命令")
        self.copy_button.connect("clicked", self.copy_udev_command)
        row.pack_start(self.copy_button, False, False, 0)

        note = Gtk.Label(label="需要管理员权限")
        note.set_xalign(0)
        note.get_style_context().add_class("dim-label")
        row.pack_start(note, False, False, 0)
        box.pack_start(row, False, False, 0)
        return box

    def build_capabilities(self, parent):
        box = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=4)

        self.pointer_cap = self.add_capability(box, "指针 / 点击 / 滚动", "可用", False)
        self.keyboard_cap = self.add_capability(box, "键盘输入", "可用", False)
        self.gesture_cap = self.add_capability(box, "系统手势", "可用", False)

        self.backend_label = Gtk.Label()
        self.backend_label.set_xalign(0)
        self.backend_label.get_style_context().add_class("dim-label")
        box.pack_start(self.backend_label, False, False, 0)

        parent.pack_start(box, False, False, 0)

    def add_capability(self, box, name, value, restricted):
        label = Gtk.Label()
        label.set_xalign(0)
        label.set_line_wrap(True)
        label.set_markup(self.capability_markup(name, value, restricted))
        box.pack_start(label, False, False, 0)
        return label

    @staticmethod
    def capability_markup(name, value, restricted):
        color = "#c0392b" if restricted else "#2e7d32"
        suffix = ""
        if restricted:
            suffix = "<span foreground='#888888'>（需要 uinput 权限）</span>"
        return f"{name}：<span foreground='{color}'><b>{value}</b>{suffix}</span>"

    def update_capabilities(self, state, permissions):
        restricted = state["restricted"]
        self.pointer_cap.set_markup(
            self.capability_markup("指针 / 点击 / 滚动", "受限" if restricted else "可用", restricted)
        )
        self.keyboard_cap.set_markup(
            self.capability_markup("键盘输入", "受限" if restricted else "可用", restricted)
        )
        self.gesture_cap.set_markup(
            self.capability_markup("系统手势", "受限" if restricted else "可用", restricted)
        )
        session_name = {"wayland": "Wayland", "x11": "X11"}.get(state["session"], "未知")
        backend = backend_name(state["session"], permissions)
        self.backend_label.set_text(f"注入后端：{backend} · 会话：{session_name}")

    def refresh(self, status=_UNSET, state=None):
        if status is _UNSET:
            status = load_status()
        state = state or permission_state()
        permissions = status_permissions(status)
        self.update_capabilities(state, permissions)

        mode = "guide" if state["restricted"] else "pair"
        if mode != self.mode:
            self.mode = mode
            if mode == "guide":
                self.set_title("TouchMouse 授权引导")
                self.pair_box.hide()
                self.guide_box.show_all()
            else:
                self.set_title("TouchMouse 配对")
                self.guide_box.hide()
                self.pair_box.show_all()

        running = status is not None and pid_alive(status.get("pid", 0))
        client = status.get("client") if running else None

        if mode == "guide":
            if not running:
                detail = "Agent 未运行"
            elif client:
                detail = "已连接"
            else:
                detail = "等待连接"
            self.state_label.set_markup(
                f"<b>需要 uinput 权限</b>  <span foreground='#888888'>· {detail}</span>"
            )
            return

        if not running:
            self.state_label.set_markup("<b>Agent 未运行</b>")
            self.addr_label.set_text("")
            self.code_label.set_markup("<span size='x-large' weight='bold'>—</span>")
            self.qr_image.clear()
            return

        if client:
            self.state_label.set_markup(
                f"<b>已连接</b> · {client.get('name', '手机')}  "
                f"<span foreground='#888888'>{client.get('addr', '')}</span>"
            )
        else:
            self.state_label.set_markup("<b>等待连接</b>")

        self.addr_label.set_text(f"{status.get('ip')}:{status.get('port')}")
        self.code_label.set_markup(
            f"<span size='x-large' weight='bold'>{status.get('token', '')}</span>"
        )

        pixbuf = load_qr_pixbuf()
        if pixbuf is not None:
            self.qr_image.set_from_pixbuf(pixbuf)

    def copy_udev_command(self, *_):
        clipboard = Gtk.Clipboard.get_default(Gdk.Display.get_default())
        clipboard.set_text(UINPUT_COMMAND, -1)
        clipboard.store()
        self.copy_button.set_label("已复制")
        GLib.timeout_add(1500, self.reset_copy_button)

    def reset_copy_button(self):
        self.copy_button.set_label("复制命令")
        return False


class TrayApp:
    def __init__(self, show_qr=False):
        self.status = None
        self.window = None

        theme_icon = pick_icon_theme_name()
        menu = self.build_menu()

        self.indicator = None
        indicator_module = app_indicator()
        if indicator_module is not None:
            self.indicator = indicator_module.Indicator.new(
                APP_ID, theme_icon, indicator_module.IndicatorCategory.APPLICATION_STATUS
            )
            self.indicator.set_status(indicator_module.IndicatorStatus.ACTIVE)
            self.indicator.set_title("TouchMouse")
            self.indicator.set_menu(menu)
            mode = "SNI/AppIndicator"
        else:
            self.icon = Gtk.StatusIcon()
            self.icon.set_from_icon_name(theme_icon)
            self.icon.set_visible(True)
            self.icon.connect("activate", lambda *_: self.show_qr_window())
            self.icon.connect("popup-menu", self.on_popup_menu)
            self.icon.connect("query-tooltip", self.on_tooltip)
            self.icon_menu = menu
            mode = "XEmbed"

        self.menu = menu
        self.mode = mode
        GLib.timeout_add(1000, self.refresh)
        self.refresh()
        if show_qr:
            GLib.idle_add(self.show_qr_window)
        print(f"[tm-tray] 托盘后端：{mode}", flush=True)

    def build_menu(self):
        menu = Gtk.Menu()

        self.state_item = Gtk.MenuItem(label="正在读取状态…")
        self.state_item.set_sensitive(False)
        menu.append(self.state_item)
        menu.append(Gtk.SeparatorMenuItem())

        self.pair_item = self.add_action(
            menu, "显示配对二维码", lambda *_: self.show_qr_window()
        )
        self.add_action(menu, "打开配对面板", lambda *_: run_quiet(["xdg-open", PANEL_URL]))
        self.copy_token_item = self.add_action(menu, "复制配对码", self.copy_token)
        menu.append(Gtk.SeparatorMenuItem())
        self.add_action(menu, "重启 Agent", self.restart_agent)
        self.add_action(menu, "退出", lambda *_: Gtk.main_quit())
        menu.show_all()
        return menu

    def add_action(self, menu, label, handler):
        item = Gtk.MenuItem(label=label)
        item.connect("activate", handler)
        menu.append(item)
        return item

    def on_popup_menu(self, icon, button, activate_time):
        self.menu.popup(None, None, Gtk.StatusIcon.position_menu, icon, button, activate_time)

    def on_tooltip(self, icon, x, y, keyboard_mode, tooltip):
        tooltip.set_text(icon.get_tooltip_text() or "TouchMouse")
        return True

    def show_qr_window(self, *_):
        if self.window is None:
            self.window = PairWindow()
        self.window.refresh()
        self.window.present()
        return False

    def copy_token(self, *_):
        token = (self.status or {}).get("token")
        if not token:
            return
        clipboard = Gtk.Clipboard.get_default(Gdk.Display.get_default())
        clipboard.set_text(token, -1)
        clipboard.store()

    def restart_agent(self, *_):
        run_quiet(["systemctl", "--user", "restart", "touchmouse"])

    def refresh(self):
        status = load_status()
        self.status = status
        state = permission_state()
        restricted = state["restricted"]
        running = status is not None and pid_alive(status.get("pid", 0))
        client = status.get("client") if running else None

        if restricted:
            if not running:
                text = "需要 uinput 权限"
            elif client:
                text = f"已连接 · {client.get('name', '手机')} · 键盘/手势受限"
            else:
                text = "等待连接 · 键盘/手势受限"
        elif not running:
            text = "Agent 未运行"
        elif client:
            text = f"已连接 · {client.get('name', '手机')}"
        else:
            text = "等待连接"

        self.state_item.set_label(text)
        self.pair_item.set_label("查看授权引导" if restricted else "显示配对二维码")
        # 授权前不提供配对信息（与弹窗隐藏二维码的原则一致）。
        self.copy_token_item.set_sensitive(not restricted)
        if self.indicator is not None:
            self.indicator.set_label(text, "TouchMouse")
        else:
            self.icon.set_tooltip_text(f"TouchMouse · {text}")
        if self.window is not None and self.window.get_visible():
            self.window.refresh(status=status, state=state)
        return True


def main():
    show_qr = "--show-qr" in sys.argv
    signal.signal(signal.SIGINT, lambda *_: Gtk.main_quit())
    signal.signal(signal.SIGTERM, lambda *_: Gtk.main_quit())
    TrayApp(show_qr=show_qr)
    Gtk.main()
    return 0


if __name__ == "__main__":
    sys.exit(main())
