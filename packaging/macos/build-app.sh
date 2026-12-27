#!/usr/bin/env bash
# Build dist/Fulgens.app from a release binary. macOS only (uses iconutil + codesign).
# Usage: packaging/macos/build-app.sh [path-to-binary] [output-dir]
#   defaults: target/release/fulgens, dist
#
# Signing:
#   - If MACOS_SIGN_IDENTITY is set, signs with hardened runtime + entitlements.plist + timestamp.
#   - Otherwise ad-hoc signs the bundle (runs locally; NOT notarized, Gatekeeper warns on download).
# Notarization is intentionally not faked here. With a Developer ID identity and credentials:
#   xcrun notarytool submit dist/fulgens-<version>-macos-<arch>.dmg \
#     --apple-id "$APPLE_ID" --team-id "$APPLE_TEAM_ID" --password "$APPLE_APP_PASSWORD" --wait
#   xcrun stapler staple dist/fulgens-<version>-macos-<arch>.dmg
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT_DIR="$(cd "$SCRIPT_DIR/../.." && pwd)"
BIN="${1:-$ROOT_DIR/target/release/fulgens}"
OUT_DIR="${2:-$ROOT_DIR/dist}"
APP="$OUT_DIR/Fulgens.app"
CONTENTS="$APP/Contents"
RESOURCES="$CONTENTS/Resources"
ASSETS="$ROOT_DIR/assets"

if [[ ! -f "$BIN" ]]; then
  echo "error: binary not found: $BIN (run 'cargo build --release' first)" >&2
  exit 1
fi

rm -rf "$APP"
mkdir -p "$CONTENTS/MacOS" "$RESOURCES"

cp "$BIN" "$CONTENTS/MacOS/fulgens"
chmod 755 "$CONTENTS/MacOS/fulgens"
cp "$SCRIPT_DIR/Info.plist" "$CONTENTS/Info.plist"
printf 'APPL????' > "$CONTENTS/PkgInfo"

# Build a .icns from the icon PNGs with iconutil. Required iconset members:
# 16, 16@2x(32), 32, 32@2x(64), 128, 128@2x(256), 256, 256@2x(512), 512, 512@2x.
# The repo has no 1024px PNG, so 512@2x falls back to the 512px image.
ICON_TMP="$(mktemp -d "${TMPDIR:-/tmp}/fulgens-icon.XXXXXX")"
trap 'rm -rf "$ICON_TMP"' EXIT
ICONSET="$ICON_TMP/Fulgens.iconset"
mkdir -p "$ICONSET"

copy_icon() { # <png size> <iconset member name>
  if [[ -f "$ASSETS/fulgens-$1.png" ]]; then
    cp "$ASSETS/fulgens-$1.png" "$ICONSET/$2"
  else
    echo "warning: assets/fulgens-$1.png missing, skipping $2" >&2
  fi
}
copy_icon 16  icon_16x16.png
copy_icon 32  icon_16x16@2x.png
copy_icon 32  icon_32x32.png
copy_icon 64  icon_32x32@2x.png
copy_icon 128 icon_128x128.png
copy_icon 256 icon_128x128@2x.png
copy_icon 256 icon_256x256.png
copy_icon 512 icon_256x256@2x.png
copy_icon 512 icon_512x512.png
copy_icon 512 icon_512x512@2x.png

if command -v iconutil >/dev/null 2>&1 && [[ -f "$ASSETS/fulgens-16.png" ]]; then
  iconutil -c icns "$ICONSET" -o "$RESOURCES/Fulgens.icns"
elif [[ -f "$ASSETS/fulgens.icns" ]]; then
  echo "warning: iconutil unavailable; falling back to prebuilt assets/fulgens.icns" >&2
  cp "$ASSETS/fulgens.icns" "$RESOURCES/Fulgens.icns"
else
  echo "error: cannot create Fulgens.icns (no iconutil and no assets/fulgens.icns)" >&2
  exit 1
fi

if [[ -n "${MACOS_SIGN_IDENTITY:-}" ]]; then
  codesign --force --options runtime --timestamp \
    --entitlements "$SCRIPT_DIR/entitlements.plist" \
    --sign "$MACOS_SIGN_IDENTITY" "$APP"
  echo "signed Fulgens.app with identity: $MACOS_SIGN_IDENTITY"
else
  codesign --force --deep --sign - "$APP"
  echo "ad-hoc signed Fulgens.app (not notarized)"
fi

echo "app bundle: $APP"
