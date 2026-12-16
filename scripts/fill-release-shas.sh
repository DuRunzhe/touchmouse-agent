#!/usr/bin/env bash
# Fill per-platform sha256 values (and version) in Formula/ and Casks/ with the
# hashes published by CI for the given tag. The formula lives in this
# repository, which is also the Homebrew tap, so commit the change with the
# release.
#
# Assets covered: macOS and Linux, each on arm64 (aarch64) and x86_64, plus the
# notarized arm64 macOS .app bundle for the Cask. Every one of them must be
# published before this script succeeds.
#
# Usage:
#   bash scripts/fill-release-shas.sh v0.0.1
#   REPO=DuRunzhe/touchmouse-agent bash scripts/fill-release-shas.sh v0.0.1
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

TAG="${1:-}"
if [ -z "$TAG" ]; then
  V=$(sed -n 's/^version = "\([0-9][^"]*\)"/\1/p' "$ROOT/agent/Cargo.toml" | head -1)
  TAG="v$V"
fi
TAG=${TAG#v}
REPO="${REPO:-DuRunzhe/touchmouse-agent}"
BASE="https://github.com/$REPO/releases/download/v$TAG"
FORMULA="$ROOT/Formula/touchmouse-agent.rb"
CASK="$ROOT/Casks/touchmouse.rb"

fetch_sha() {
  local asset="$1" sha tmp
  sha="$(curl -fsSL --retry 4 --retry-all-errors "$BASE/$asset.sha256" 2>/dev/null | tr -d '[:space:]')"
  if [[ -z "$sha" ]]; then
    # The releases/download gateway occasionally answers 504; the API route
    # used by the gh CLI serves the same asset.
    tmp="$(mktemp -d)"
    gh release download "v$TAG" --repo "$REPO" --pattern "$asset.sha256" --dir "$tmp" --clobber \
      >/dev/null 2>&1 || true
    if [[ -f "$tmp/$asset.sha256" ]]; then
      sha="$(tr -d '[:space:]' < "$tmp/$asset.sha256")"
    fi
    rm -rf "$tmp"
  fi
  printf '%s' "$sha"
  [[ -n "$sha" ]]
}

ARM_MAC=$(fetch_sha touchmouse-agent-aarch64-apple-darwin.tar.gz) \
  || { echo "cannot fetch aarch64-apple-darwin sha (release v$TAG not ready?)" >&2; exit 1; }
X64_MAC=$(fetch_sha touchmouse-agent-x86_64-apple-darwin.tar.gz) \
  || { echo "cannot fetch x86_64-apple-darwin sha (release v$TAG not ready?)" >&2; exit 1; }
X64_LINUX=$(fetch_sha touchmouse-agent-x86_64-unknown-linux-gnu.tar.gz) \
  || { echo "cannot fetch x86_64-unknown-linux-gnu sha (release v$TAG not ready?)" >&2; exit 1; }
ARM_LINUX=$(fetch_sha touchmouse-agent-aarch64-unknown-linux-gnu.tar.gz) \
  || { echo "cannot fetch aarch64-unknown-linux-gnu sha (release v$TAG not ready?)" >&2; exit 1; }
ARM_APP=$(fetch_sha touchmouse-agent-aarch64-apple-darwin.app.tar.gz) \
  || { echo "cannot fetch aarch64-apple-darwin.app sha (notarized app not ready?)" >&2; exit 1; }
X64_APP=$(fetch_sha touchmouse-agent-x86_64-apple-darwin.app.tar.gz) \
  || { echo "cannot fetch x86_64-apple-darwin.app sha (notarized app not ready?)" >&2; exit 1; }

echo "v$TAG  mac arm64   = $ARM_MAC"
echo "v$TAG  mac x86_64  = $X64_MAC"
echo "v$TAG  linux arm64 = $ARM_LINUX"
echo "v$TAG  linux x64   = $X64_LINUX"
echo "v$TAG  mac app arm64 = $ARM_APP"
echo "v$TAG  mac app x64   = $X64_APP"

python3 - "$FORMULA" "$CASK" "$TAG" "$ARM_MAC" "$X64_MAC" "$ARM_LINUX" "$X64_LINUX" "$ARM_APP" "$X64_APP" <<'PY'
import re
import sys

formula_path, cask_path, version, arm_mac, x64_mac, arm_linux, x64_linux, arm_app, x64_app = sys.argv[1:10]

def substitute(path, pattern, replacement):
    text = open(path, encoding="utf-8").read()
    new, count = re.subn(pattern, replacement, text, count=1, flags=re.M)
    if count != 1:
        raise SystemExit(f"failed to update {path}: pattern not found ({pattern!r})")
    open(path, "w", encoding="utf-8").write(new)

substitute(formula_path, r'^  version "[^"]*"', f'  version "{version}"')
for asset, sha in (
    ("aarch64-apple-darwin", arm_mac),
    ("x86_64-apple-darwin", x64_mac),
    ("aarch64-unknown-linux-gnu", arm_linux),
    ("x86_64-unknown-linux-gnu", x64_linux),
):
    substitute(
        formula_path,
        rf'(touchmouse-agent-{re.escape(asset)}\.tar\.gz"\n\s*sha256 ")[^"]*(")',
        rf'\g<1>{sha}\g<2>',
    )

substitute(cask_path, r'^  version "[^"]*"', f'  version "{version}"')
for asset, sha in (
    ("aarch64-apple-darwin", arm_app),
    ("x86_64-apple-darwin", x64_app),
):
    substitute(
        cask_path,
        rf'(touchmouse-agent-{re.escape(asset)}\.app\.tar\.gz"\n\s*sha256 ")[^"]*(")',
        rf'\g<1>{sha}\g<2>',
    )
print("formula and cask updated")
PY
