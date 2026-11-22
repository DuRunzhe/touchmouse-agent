#!/usr/bin/env bash
# 在 Linux 上一键验证：构建 → 单测 → 起 Agent → 发一段指针/点击 → 打印日志。
#
# 用法：
#   scripts/verify-linux.sh
#   PREFIX=/path/to/root scripts/verify-linux.sh
#
# Wayland 需要 /dev/uinput 写权限（见 docs/linux.md），X11 需要 DISPLAY。
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
AGENT_DIR="$ROOT/agent"
TOKEN="${TOKEN:-123456}"

echo "▶ 环境"
uname -a
echo "XDG_SESSION_TYPE=${XDG_SESSION_TYPE:-<unset>}  DISPLAY=${DISPLAY:-<unset>}  WAYLAND_DISPLAY=${WAYLAND_DISPLAY:-<unset>}"
[[ -w /dev/uinput ]] && echo "/dev/uinput 可写 ✅" || echo "/dev/uinput 不可写（Wayland 需要 udev 规则）"

echo "▶ 构建 + 单测"
cd "$AGENT_DIR"
cargo build --release
cargo test --quiet

echo "▶ 启动 Agent（--local）"
./target/release/tm-agent --local --token "$TOKEN" --no-qr >/tmp/tm-agent-verify.log 2>&1 &
AGENT_PID=$!
trap 'kill "$AGENT_PID" 2>/dev/null || true' EXIT
sleep 0.8

echo "▶ 发送指针轨迹 + 点击 + 滚动"
./target/release/tm-sim --host 127.0.0.1 --token "$TOKEN" --seconds 2 || true

sleep 0.3
echo "▶ Agent 日志"
cat /tmp/tm-agent-verify.log

echo
echo "✅ 完成。若上面出现「注入后端：X11 / uinput」，说明后端初始化成功。"
echo "   鼠标是否真的动了取决于当前会话与权限。"
