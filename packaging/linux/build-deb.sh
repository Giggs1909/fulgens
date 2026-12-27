#!/usr/bin/env bash
# Build a Debian/Ubuntu .deb for Fulgens using dpkg-deb:
#   dist/fulgens_<version>_<arch>.deb (+ .sha256)
# <arch> comes from `dpkg --print-architecture` (amd64, arm64, ...).
# Usage: packaging/linux/build-deb.sh [path-to-binary] [output-dir]
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT_DIR="$(cd "$SCRIPT_DIR/../.." && pwd)"
BIN="${1:-$ROOT_DIR/target/release/fulgens}"
OUT_DIR="${2:-$ROOT_DIR/dist}"

if [[ ! -f "$BIN" ]]; then
  echo "error: binary not found: $BIN (run 'cargo build --release' first)" >&2
  exit 1
fi
if ! command -v dpkg-deb >/dev/null 2>&1; then
  echo "error: dpkg-deb not found (install dpkg-dev)" >&2
  exit 1
fi

VERSION="$(awk -F'"' '/^version = / {print $2; exit}' "$ROOT_DIR/Cargo.toml")"
if [[ -z "$VERSION" ]]; then
  echo "error: could not read [package] version from $ROOT_DIR/Cargo.toml" >&2
  exit 1
fi
ARCH="${FULGENS_DEB_ARCH:-$(dpkg --print-architecture)}"
NAME="fulgens_${VERSION}_${ARCH}"
PKG_DIR="$(mktemp -d "${TMPDIR:-/tmp}/fulgens-deb.XXXXXX")"
trap 'rm -rf "$PKG_DIR"' EXIT

install -d "$PKG_DIR/DEBIAN" \
  "$PKG_DIR/usr/bin" \
  "$PKG_DIR/usr/share/applications" \
  "$PKG_DIR/usr/share/icons/hicolor/256x256/apps" \
  "$PKG_DIR/usr/share/icons/hicolor/512x512/apps" \
  "$PKG_DIR/usr/share/doc/fulgens"

install -m 755 "$BIN" "$PKG_DIR/usr/bin/fulgens"
install -m 644 "$SCRIPT_DIR/fulgens.desktop" "$PKG_DIR/usr/share/applications/fulgens.desktop"
install -m 644 "$ROOT_DIR/assets/fulgens-256.png" "$PKG_DIR/usr/share/icons/hicolor/256x256/apps/fulgens.png"
install -m 644 "$ROOT_DIR/assets/fulgens-512.png" "$PKG_DIR/usr/share/icons/hicolor/512x512/apps/fulgens.png"
install -m 644 "$ROOT_DIR/README.md" "$PKG_DIR/usr/share/doc/fulgens/README.md"
install -m 644 "$ROOT_DIR/LICENSE" "$PKG_DIR/usr/share/doc/fulgens/LICENSE"
install -m 644 "$ROOT_DIR/THIRD_PARTY_NOTICES.md" "$PKG_DIR/usr/share/doc/fulgens/THIRD_PARTY_NOTICES.md"
install -m 644 "$ROOT_DIR/CHANGELOG.md" "$PKG_DIR/usr/share/doc/fulgens/CHANGELOG.md"

INSTALLED_KB="$(du -sk --exclude=DEBIAN "$PKG_DIR" | cut -f1)"

# Runtime deps reflect what wry (WebKitGTK 4.1) and tao (GTK 3) link against.
# libwebkit2gtk-4.1-0 pulls in libsoup-3.0 / libjavascriptcoregtk-4.1 on Debian/Ubuntu.
cat > "$PKG_DIR/DEBIAN/control" <<EOF
Package: fulgens
Version: ${VERSION}
Section: web
Priority: optional
Architecture: ${ARCH}
Depends: libwebkit2gtk-4.1-0, libgtk-3-0
Installed-Size: ${INSTALLED_KB}
Maintainer: Giggs1909 <noreply@users.noreply.github.com>
Homepage: https://github.com/Giggs1909/fulgens
Description: Lightweight Rust browser with Shields, TurboDL, and a magnetic UI
 Fulgens is a lightweight desktop web browser built with Rust, tao and wry.
 It uses the system WebKitGTK 4.1 webview on Linux and provides Shields,
 TurboDL downloads and a compact browser UI.
EOF

chmod 644 "$PKG_DIR/DEBIAN/control"
mkdir -p "$OUT_DIR"
DEB="$OUT_DIR/${NAME}.deb"
dpkg-deb --build --root-owner-group "$PKG_DIR" "$DEB"

if command -v sha256sum >/dev/null 2>&1; then
  (cd "$OUT_DIR" && sha256sum "${NAME}.deb" > "${NAME}.deb.sha256")
else
  (cd "$OUT_DIR" && shasum -a 256 "${NAME}.deb" > "${NAME}.deb.sha256")
fi

echo "deb: $DEB"
cat "$DEB.sha256"
