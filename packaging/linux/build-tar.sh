#!/usr/bin/env bash
# Package a Linux release tarball:
#   dist/fulgens-<version>-linux-<x64|arm64>.tar.gz (+ .sha256)
# Top-level folder fulgens-<version>-linux-<arch>/ holds the binary, docs, desktop file and icon.
# Usage: packaging/linux/build-tar.sh [path-to-binary] [output-dir]
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT_DIR="$(cd "$SCRIPT_DIR/../.." && pwd)"
BIN="${1:-$ROOT_DIR/target/release/fulgens}"
OUT_DIR="${2:-$ROOT_DIR/dist}"

if [[ ! -f "$BIN" ]]; then
  echo "error: binary not found: $BIN (run 'cargo build --release' first)" >&2
  exit 1
fi

VERSION="$(awk -F'"' '/^version = / {print $2; exit}' "$ROOT_DIR/Cargo.toml")"
if [[ -z "$VERSION" ]]; then
  echo "error: could not read [package] version from $ROOT_DIR/Cargo.toml" >&2
  exit 1
fi

case "$(uname -m)" in
  x86_64 | amd64) ARCH="x64" ;;
  aarch64 | arm64) ARCH="arm64" ;;
  *) ARCH="$(uname -m)" ;;
esac

NAME="fulgens-${VERSION}-linux-${ARCH}"
# Hidden staging dir: "$OUT_DIR/$NAME" is also the staged raw executable path.
STAGE="$OUT_DIR/.stage-$NAME"
TARBALL="$OUT_DIR/$NAME.tar.gz"

if command -v sha256sum >/dev/null 2>&1; then
  SHA_CMD=(sha256sum)
else
  SHA_CMD=(shasum -a 256)
fi

mkdir -p "$OUT_DIR"
rm -rf "$STAGE"
BUNDLE="$STAGE/$NAME"
mkdir -p "$BUNDLE"

install -m 755 "$BIN" "$BUNDLE/fulgens"
install -m 644 "$ROOT_DIR/README.md" "$BUNDLE/README.md"
install -m 644 "$ROOT_DIR/LICENSE" "$BUNDLE/LICENSE"
install -m 644 "$ROOT_DIR/THIRD_PARTY_NOTICES.md" "$BUNDLE/THIRD_PARTY_NOTICES.md"
install -m 644 "$ROOT_DIR/CHANGELOG.md" "$BUNDLE/CHANGELOG.md"
install -m 644 "$SCRIPT_DIR/fulgens.desktop" "$BUNDLE/fulgens.desktop"
install -m 644 "$ROOT_DIR/assets/fulgens-256.png" "$BUNDLE/fulgens.png"

tar -C "$STAGE" -czf "$TARBALL" "$NAME"
rm -rf "$STAGE"

(cd "$OUT_DIR" && "${SHA_CMD[@]}" "$NAME.tar.gz" > "$NAME.tar.gz.sha256")

echo "tarball: $TARBALL"
cat "$TARBALL.sha256"
