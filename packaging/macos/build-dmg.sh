#!/usr/bin/env bash
# Build dist/fulgens-<version>-macos-<arch>.dmg (+ .sha256) from dist/Fulgens.app.
# macOS only (uses hdiutil, ditto, shasum). Uses the host arch via `uname -m` unless
# FULGENS_ARCH is set (CI builds a universal binary and sets FULGENS_ARCH=universal).
# Usage: packaging/macos/build-dmg.sh [path-to-Fulgens.app] [output-dir]
# Optional: MACOS_SIGN_IDENTITY signs the DMG (notarization is a separate manual step).
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT_DIR="$(cd "$SCRIPT_DIR/../.." && pwd)"
APP="${1:-$ROOT_DIR/dist/Fulgens.app}"
OUT_DIR="${2:-$ROOT_DIR/dist}"

VERSION="$(sed -n 's/^version = "\(.*\)"/\1/p' "$ROOT_DIR/Cargo.toml" | head -n1)"
if [[ -z "$VERSION" ]]; then
  echo "error: could not read [package] version from $ROOT_DIR/Cargo.toml" >&2
  exit 1
fi
ARCH="${FULGENS_ARCH:-$(uname -m)}"
DMG_NAME="fulgens-${VERSION}-macos-${ARCH}.dmg"
DMG="$OUT_DIR/$DMG_NAME"

if [[ ! -d "$APP" ]]; then
  echo "error: app bundle not found: $APP (run packaging/macos/build-app.sh first)" >&2
  exit 1
fi
if ! command -v hdiutil >/dev/null 2>&1; then
  echo "error: hdiutil not found; DMG creation requires macOS" >&2
  exit 1
fi

mkdir -p "$OUT_DIR"
STAGE="$(mktemp -d "${TMPDIR:-/tmp}/fulgens-dmg.XXXXXX")"
trap 'rm -rf "$STAGE"' EXIT

ditto "$APP" "$STAGE/Fulgens.app"
ln -s /Applications "$STAGE/Applications"

rm -f "$DMG"
hdiutil create -volname "Fulgens" -srcfolder "$STAGE" -ov -format UDZO "$DMG"

if [[ -n "${MACOS_SIGN_IDENTITY:-}" ]]; then
  codesign --force --sign "$MACOS_SIGN_IDENTITY" --timestamp "$DMG"
fi

(cd "$OUT_DIR" && shasum -a 256 "$DMG_NAME" > "$DMG_NAME.sha256")

echo "dmg: $DMG"
cat "$DMG.sha256"
