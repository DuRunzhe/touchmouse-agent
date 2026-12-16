#!/usr/bin/env bash
# Developer ID sign + notarize + staple the macOS .app bundle.
#
# Prerequisites (one-time, for local runs):
#   xcrun notarytool store-credentials "AC_API_KEY" \
#     --key-id <KEY_ID> --issuer-id <ISSUER_ID> --key <AuthKey_XXXX.p8>
#
# Usage:
#   TM_SIGN_IDENTITY="Developer ID Application: Your Name (TEAMID)" \
#   TM_TEAM_ID="TEAMID" \
#   TM_NOTARY_PROFILE="AC_API_KEY" \
#   scripts/notarize-macos-app.sh
#
# Or with a direct API-key file (used by CI, no keychain prompts):
#   TM_SIGN_IDENTITY="Developer ID Application: ..." \
#   TM_NOTARY_KEY_FILE=/path/AuthKey_XXXX.p8 \
#   TM_NOTARY_KEY_ID=XXXX TM_NOTARY_ISSUER_ID=uuid \
#   scripts/notarize-macos-app.sh
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
APP="$ROOT/build/TouchMouse.app"
IDENTITY="${TM_SIGN_IDENTITY:?set TM_SIGN_IDENTITY to the Developer ID identity}"
PROFILE="${TM_NOTARY_PROFILE:-}"

# 1) Repackage and sign with the Developer ID identity (hardened runtime).
TM_SIGN_IDENTITY="$IDENTITY" "$ROOT/scripts/package-macos-app.sh"

# 2) Zip keeping the parent folder, as notarytool requires.
STAGING=$(mktemp -d)
trap 'rm -rf "$STAGING"' EXIT
ZIP="$STAGING/TouchMouse.zip"
ditto -c -k --keepParent "$APP" "$ZIP"

# 3) Submit and wait for Apple's verdict (typically 1-5 minutes). Prefer
# direct API-key credentials (no keychain prompts on headless CI); fall back
# to a stored keychain profile for local runs.
if [[ -n "${TM_NOTARY_KEY_FILE:-}" ]]; then
  xcrun notarytool submit "$ZIP" \
    --key "$TM_NOTARY_KEY_FILE" \
    --key-id "${TM_NOTARY_KEY_ID:?set TM_NOTARY_KEY_ID}" \
    --issuer "${TM_NOTARY_ISSUER_ID:?set TM_NOTARY_ISSUER_ID}" \
    --wait
else
  xcrun notarytool submit "$ZIP" \
    --keychain-profile "${PROFILE:?set TM_NOTARY_PROFILE or TM_NOTARY_KEY_FILE}" \
    --team-id "${TM_TEAM_ID:?set TM_TEAM_ID when using a keychain profile}" \
    --wait
fi

# 4) Staple the ticket into the bundle and validate it.
xcrun stapler staple "$APP"
xcrun stapler validate "$APP"

# 5) Sanity checks: signature chain and Gatekeeper assessment.
codesign --verify --deep --strict --verbose=2 "$APP"
spctl -a -vv --type execute "$APP"

echo "notarized and stapled: $APP"
