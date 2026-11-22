#!/usr/bin/env bash
# 构建 macOS 菜单栏 App（内置 tm-agent）。
#
#   scripts/build-menubar.sh            # 构建到 build/TouchMouse.app
#   scripts/build-menubar.sh --open     # 构建并启动
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
SRC="$ROOT/menubar/Sources"
OUT="$ROOT/build/TouchMouse.app"
AGENT="$ROOT/agent/target/release/tm-agent"
ENTITLEMENTS="$ROOT/menubar/TouchMouse.entitlements"

# 总是增量编译：cargo 会自行判断是否需要重编，避免把旧二进制打进 App。
echo "▶ 编译 agent"
(cd "$ROOT/agent" && cargo build --release)

echo "▶ 清理 $OUT"
rm -rf "$OUT"
mkdir -p "$OUT/Contents/MacOS" "$OUT/Contents/Resources"

echo "▶ 编译 SwiftUI 菜单栏"
swiftc \
  -O \
  -parse-as-library \
  -swift-version 5 \
  -target arm64-apple-macos13.0 \
  "$SRC"/*.swift \
  -o "$OUT/Contents/MacOS/TouchMouse"

cp "$ROOT/menubar/Info.plist" "$OUT/Contents/Info.plist"
cp "$AGENT" "$OUT/Contents/Resources/tm-agent"
chmod +x "$OUT/Contents/Resources/tm-agent"

# 默认 ad-hoc 签名；发布或长期使用请设置 CODESIGN_IDENTITY 为你的 Developer ID，
# 以便 macOS 的辅助功能授权在重编译后保留。
IDENTITY="${CODESIGN_IDENTITY:--}"
SIGNED=0
CS_ERR="$(mktemp)"
if codesign --force --sign "$IDENTITY" --entitlements "$ENTITLEMENTS" \
    "$OUT/Contents/Resources/tm-agent" 2>"$CS_ERR" \
  && codesign --force --options runtime --entitlements "$ENTITLEMENTS" \
    --sign "$IDENTITY" "$OUT" 2>>"$CS_ERR"; then
  SIGNED=1
  echo "▶ 已用 Developer ID 签名（辅助功能授权可跨重启保留）"
fi
if [[ "$SIGNED" -eq 0 ]]; then
  echo "▶ Developer ID 签名失败，原因："
  tail -3 "$CS_ERR"
  echo "▶ 改用 ad-hoc 签名（重编译后需重新授权辅助功能）"
  codesign --force --sign - --entitlements "$ENTITLEMENTS" \
    "$OUT/Contents/Resources/tm-agent" >/dev/null 2>&1 || true
  codesign --force --sign - --entitlements "$ENTITLEMENTS" "$OUT" >/dev/null 2>&1 || true
fi

echo "✅ $OUT"
if [[ "${1:-}" == "--open" ]]; then
  open "$OUT"
  echo "▶ 已启动，看右上角菜单栏的鼠标图标"
fi
