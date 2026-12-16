#!/usr/bin/env bash
# Build, stamp and sign the TouchMouse macOS menu bar app.
#
# Usage:
#   VERSION=0.0.1 TM_SIGN_IDENTITY="Developer ID Application: Name (TEAMID)" \
#     scripts/package-macos-app.sh
#
# Without TM_SIGN_IDENTITY (or CODESIGN_IDENTITY) the app is ad-hoc signed for
# local development. Production releases set a Developer ID identity so the
# bundle can be notarized.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
SRC="$ROOT/menubar/Sources"
OUT="$ROOT/build/TouchMouse.app"
ENTITLEMENTS="$ROOT/menubar/TouchMouse.entitlements"
VERSION="${VERSION:-$(sed -n 's/^version = "\([0-9][^"]*\)"/\1/p' "$ROOT/agent/Cargo.toml" | head -1)}"
IDENTITY="${TM_SIGN_IDENTITY:-${CODESIGN_IDENTITY:-}}"
ARCH="${MENUBAR_ARCH:-$(uname -m)}"
case "$ARCH" in
  arm64) SWIFT_TARGET="arm64-apple-macos13.0"; DEFAULT_AGENT_TARGET="aarch64-apple-darwin" ;;
  x86_64) SWIFT_TARGET="x86_64-apple-macos13.0"; DEFAULT_AGENT_TARGET="x86_64-apple-darwin" ;;
  *) echo "unsupported arch: $ARCH" >&2; exit 1 ;;
esac
AGENT_TARGET="${AGENT_TARGET:-$DEFAULT_AGENT_TARGET}"
AGENT="$ROOT/agent/target/$AGENT_TARGET/release/tm-agent"

echo "▶ build agent ($AGENT_TARGET)"
(cd "$ROOT/agent" && cargo build --release --locked --target "$AGENT_TARGET")

echo "▶ build menu bar app"
rm -rf "$OUT"
mkdir -p "$OUT/Contents/MacOS" "$OUT/Contents/Resources"
swiftc \
  -O \
  -parse-as-library \
  -swift-version 5 \
  -target "$SWIFT_TARGET" \
  "$SRC"/*.swift \
  -o "$OUT/Contents/MacOS/TouchMouse"

cp "$ROOT/menubar/Info.plist" "$OUT/Contents/Info.plist"
cp "$AGENT" "$OUT/Contents/Resources/tm-agent"
chmod +x "$OUT/Contents/Resources/tm-agent"
cp "$ROOT/icons/AppIcon.icns" "$OUT/Contents/Resources/AppIcon.icns"
if [ -d "$ROOT/menubar/Resources" ]; then
  for lproj in "$ROOT/menubar/Resources"/*.lproj; do
    [ -d "$lproj" ] || continue
    cp -R "$lproj" "$OUT/Contents/Resources/"
  done
fi

# Stamp the release version from the tag (or Cargo.toml for local builds).
/usr/libexec/PlistBuddy -c "Set :CFBundleShortVersionString $VERSION" "$OUT/Contents/Info.plist"
/usr/libexec/PlistBuddy -c "Set :CFBundleVersion $VERSION" "$OUT/Contents/Info.plist"

if [[ -n "$IDENTITY" ]]; then
  echo "▶ sign with $IDENTITY"
  codesign --force --options runtime --timestamp --sign "$IDENTITY" \
    --entitlements "$ENTITLEMENTS" "$OUT/Contents/Resources/tm-agent"
  codesign --force --options runtime --timestamp --sign "$IDENTITY" \
    --entitlements "$ENTITLEMENTS" "$OUT"
else
  echo "▶ ad-hoc sign"
  codesign --force --sign - --entitlements "$ENTITLEMENTS" \
    "$OUT/Contents/Resources/tm-agent" >/dev/null 2>&1 || true
  codesign --force --sign - --entitlements "$ENTITLEMENTS" "$OUT" >/dev/null 2>&1 || true
fi

echo "$OUT"
