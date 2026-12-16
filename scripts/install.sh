#!/bin/sh
# Install TouchMouse Agent on macOS / Linux from a GitHub Release.
#
# Usage:
#   curl -fsSL https://raw.githubusercontent.com/DuRunzhe/touchmouse-agent/main/scripts/install.sh | sh
#   # pin a version:
#   VERSION=0.0.1 curl -fsSL ... | sh
#   # install elsewhere (root):
#   PREFIX=/usr/local/bin curl -fsSL ... | sh
set -eu

REPO="DuRunzhe/touchmouse-agent"
VERSION="${VERSION:-}"

# Resolve the newest release automatically. VERSION is optional and only pins
# an older build; each source below is tried in turn so a blocked or
# rate-limited endpoint never forces the caller to specify a version.
resolve_latest_version() {
  version=$(curl -fsSL --max-time 15 "https://api.github.com/repos/$REPO/releases/latest" 2>/dev/null \
    | sed -n 's/.*"tag_name"[[:space:]]*:[[:space:]]*"\([^"]*\)".*/\1/p' | head -n1)
  if [ -n "$version" ]; then
    printf '%s' "${version#v}"
    return
  fi
  location=$(curl -fsS --max-time 15 -o /dev/null -w '%{redirect_url}' "https://github.com/$REPO/releases/latest" 2>/dev/null || true)
  case "$location" in
    */releases/tag/*)
      version=${location##*/releases/tag/}
      [ -n "$version" ] && { printf '%s' "${version#v}"; return; }
      ;;
  esac
  :
}

if [ -z "$VERSION" ] || [ "$VERSION" = "latest" ]; then
  VERSION=$(resolve_latest_version)
fi
if [ -z "$VERSION" ]; then
  echo "无法自动获取最新版本：GitHub API 与 releases 页面均不可达。" >&2
  echo "请检查网络后重试，或临时用 VERSION=0.0.1 显式指定版本安装。" >&2
  exit 1
fi

OS=$(uname -s)
ARCH=$(uname -m)
case "$OS-$ARCH" in
  Darwin-arm64)             TARGET=aarch64-apple-darwin ;;
  Darwin-x86_64|Darwin-amd64) TARGET=x86_64-apple-darwin ;;
  Linux-x86_64|Linux-amd64) TARGET=x86_64-unknown-linux-gnu ;;
  Linux-aarch64|Linux-arm64) TARGET=aarch64-unknown-linux-gnu ;;
  Linux-armv7l|Linux-armv6l|Linux-i686|Linux-i386)
    echo "暂不支持 32 位 Linux（$ARCH）；请改用 x86_64 或 ARM64（aarch64）版本，或从源码构建：cargo build --release" >&2
    exit 1 ;;
  *) echo "暂不支持的平台: $OS-$ARCH" >&2; exit 1 ;;
esac

BASE="https://github.com/$REPO/releases/download/v$VERSION"
ASSET="touchmouse-agent-$TARGET.tar.gz"
PREFIX="${PREFIX:-$HOME/.local/bin}"

TMP=$(mktemp -d)
trap 'rm -rf "$TMP"' EXIT

echo "下载 ${ASSET} (v${VERSION}) ..."
curl -fL --retry 3 --retry-delay 2 -sS "$BASE/$ASSET" -o "$TMP/$ASSET" || {
  echo "该平台/版本制品暂未发布（${TARGET} @ v${VERSION}）" >&2
  echo "请查看 https://github.com/${REPO}/releases 确认可用版本" >&2
  exit 1
}

# Verify against the bare-hex .sha256 sidecar published next to the asset.
if curl -fsSL --retry 2 "$BASE/$ASSET.sha256" -o "$TMP/$ASSET.sha256" 2>/dev/null; then
  if command -v shasum >/dev/null 2>&1; then
    ACTUAL=$(shasum -a 256 "$TMP/$ASSET" | awk '{print $1}')
  else
    ACTUAL=$(sha256sum "$TMP/$ASSET" | awk '{print $1}')
  fi
  EXPECTED=$(tr -d '[:space:]' < "$TMP/$ASSET.sha256")
  [ "$ACTUAL" = "$EXPECTED" ] || { echo "SHA256 校验失败" >&2; exit 1; }
  echo "SHA256 校验通过"
else
  echo "警告: 未找到 .sha256 校验文件，跳过校验" >&2
fi

mkdir -p "$TMP/extract" "$PREFIX"
tar -xzf "$TMP/$ASSET" -C "$TMP/extract"
install -m 755 "$TMP/extract/tm-agent" "$PREFIX/tm-agent"
install -m 755 "$TMP/extract/tm-sim" "$PREFIX/tm-sim"

if [ "$OS" = "Linux" ]; then
  DATA="${XDG_DATA_HOME:-$HOME/.local/share}"
  mkdir -p "$DATA/touchmouse" "$DATA/applications"
  if [ -f "$TMP/extract/tm-tray.py" ]; then
    install -m 755 "$TMP/extract/tm-tray.py" "$DATA/touchmouse/tm-tray.py"
  fi
  if [ -f "$TMP/extract/touchmouse.desktop" ]; then
    install -m 644 "$TMP/extract/touchmouse.desktop" "$DATA/applications/touchmouse.desktop"
  fi
  if [ -f "$DATA/touchmouse/tm-tray.py" ]; then
    cat > "$DATA/applications/touchmouse-tray.desktop" <<EOF
[Desktop Entry]
Type=Application
Name=TouchMouse Tray
Exec=python3 $DATA/touchmouse/tm-tray.py
Terminal=false
Categories=Utility;
EOF
  fi
  echo "已安装 Linux 托盘：$DATA/touchmouse/tm-tray.py"
  echo "Wayland 需要 /dev/uinput 写权限（见 docs/linux.md）；托盘依赖 python3-gi / GTK 3。"
fi

# macOS: also install the notarized .app bundle, so the app shows up in
# Launchpad / Spotlight and can be started with `open -a TouchMouse`.
if [ "$OS" = "Darwin" ]; then
  APP_ASSET="touchmouse-agent-$TARGET.app.tar.gz"
  echo "下载 ${APP_ASSET} (v${VERSION}) ..."
  if curl -fL --retry 3 --retry-delay 2 -sS "$BASE/$APP_ASSET" -o "$TMP/$APP_ASSET" 2>/dev/null; then
    if curl -fsSL --retry 2 "$BASE/$APP_ASSET.sha256" -o "$TMP/$APP_ASSET.sha256" 2>/dev/null; then
      if command -v shasum >/dev/null 2>&1; then
        ACTUAL=$(shasum -a 256 "$TMP/$APP_ASSET" | awk '{print $1}')
      else
        ACTUAL=$(sha256sum "$TMP/$APP_ASSET" | awk '{print $1}')
      fi
      EXPECTED=$(tr -d '[:space:]' < "$TMP/$APP_ASSET.sha256")
      [ "$ACTUAL" = "$EXPECTED" ] || { echo "SHA256 校验失败（${APP_ASSET}）" >&2; exit 1; }
      echo "SHA256 校验通过（${APP_ASSET}）"
    else
      echo "警告: 未找到 $APP_ASSET.sha256 校验文件，跳过校验" >&2
    fi
    mkdir -p "$TMP/app"
    tar -xzf "$TMP/$APP_ASSET" -C "$TMP/app"
    APP_DIR=""
    for candidate in /Applications "$HOME/Applications"; do
      if mkdir -p "$candidate" 2>/dev/null && [ -w "$candidate" ]; then
        rm -rf "$candidate/TouchMouse.app"
        cp -R "$TMP/app/TouchMouse.app" "$candidate/"
        APP_DIR="$candidate"
        break
      fi
    done
    if [ -n "$APP_DIR" ]; then
      echo "已安装 .app：${APP_DIR}/TouchMouse.app"
      echo "可用 open -a TouchMouse 或从启动台（Launchpad）启动"
    else
      echo "警告: 无法写入 /Applications 或 ~/Applications，未能安装 .app" >&2
    fi
  else
    echo "注意: 该版本未随 Release 发布 ${TARGET} 的 .app，仅安装命令行二进制" >&2
  fi
fi

echo "已安装: ${PREFIX}/tm-agent, ${PREFIX}/tm-sim (v${VERSION})"
case ":$PATH:" in
  *":$PREFIX:"*) ;;
  *) echo "请将 ${PREFIX} 加入 PATH：export PATH=\"${PREFIX}:\$PATH\"" ;;
esac
echo "macOS 首次使用请在 系统设置 → 隐私与安全性 → 辅助功能 中授权 TouchMouse。"
echo "运行 tm-agent --help 查看命令行选项；macOS 也可直接启动 TouchMouse.app。"
