#!/usr/bin/env bash
# Linux 一键安装：构建 Agent、装到 ~/.local/bin、注册 systemd 用户服务与桌面入口。
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
BIN_DIR="$HOME/.local/bin"
APP_DIR="$HOME/.local/share/applications"
UNIT_DIR="$HOME/.config/systemd/user"

echo "▶ 构建"
(cd "$ROOT/agent" && cargo build --release)

echo "▶ 安装二进制到 $BIN_DIR"
mkdir -p "$BIN_DIR"
install -m 755 "$ROOT/agent/target/release/tm-agent" "$BIN_DIR/tm-agent"
install -m 755 "$ROOT/agent/target/release/tm-sim" "$BIN_DIR/tm-sim" || true

echo "▶ 托盘脚本"
SHARE_DIR="$HOME/.local/share/touchmouse"
mkdir -p "$SHARE_DIR"
install -m 755 "$ROOT/linux/tm-tray.py" "$SHARE_DIR/tm-tray.py"
mkdir -p "$HOME/.config/autostart"
cat > "$HOME/.config/autostart/touchmouse-tray.desktop" <<EOF
[Desktop Entry]
Type=Application
Name=TouchMouse Tray
Exec=python3 $SHARE_DIR/tm-tray.py
X-GNOME-Autostart-enabled=true
EOF

echo "▶ 桌面入口"
mkdir -p "$APP_DIR"
install -m 644 "$ROOT/linux/touchmouse.desktop" "$APP_DIR/touchmouse.desktop"
command -v update-desktop-database >/dev/null && update-desktop-database "$APP_DIR" >/dev/null 2>&1 || true

echo "▶ systemd 用户服务"
mkdir -p "$UNIT_DIR"
cat > "$UNIT_DIR/touchmouse.service" <<EOF
[Unit]
Description=TouchMouse Agent
After=graphical-session.target

[Service]
# X11 注入必须有这两个环境变量；否则 systemd 下 XTest 会静默失效。
Environment=DISPLAY=:0
Environment=XAUTHORITY=%h/.Xauthority
ExecStart=%h/.local/bin/tm-agent --no-qr
Restart=on-failure
RestartSec=2

[Install]
WantedBy=default.target
EOF
systemctl --user daemon-reload 2>/dev/null || true

cat <<'EOF'

✅ 安装完成

启动 / 查看状态：
  systemctl --user enable --now touchmouse     # 开机自启并立即启动
  systemctl --user status touchmouse
  journalctl --user -u touchmouse -f           # 日志

配对面板：
  http://127.0.0.1:47655    （应用菜单里的 TouchMouse 也会打开它）

托盘已加入自启动（XFCE/MATE/Cinnamon 的 XEmbed 托盘可直接显示）。
Wayland 用户别忘了 /dev/uinput 权限（见 docs/linux.md）。
EOF
