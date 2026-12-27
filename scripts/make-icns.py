#!/usr/bin/env python3
"""Build a PNG-based Apple ICNS file from assets/fulgens-<size>.png.

Usage: python scripts/make-icns.py [--assets assets] [--out assets/fulgens.icns]

Only depends on the Python standard library. Writes big-endian ICNS chunks:
'icns' magic + total length, then (type, chunk length incl. 8-byte header, PNG).
"""

from __future__ import annotations

import argparse
import struct
import sys
from pathlib import Path

# (ICNS type, PNG source size, intended point size) -- PNG payloads from macOS 10.7+.
CHUNKS = [
    ("icp4", 16),   # 16x16
    ("icp5", 32),   # 32x32 (also 16@2x)
    ("icp6", 64),   # 64x64 (also 32@2x)
    ("ic07", 128),  # 128x128
    ("ic08", 256),  # 256x256
    ("ic09", 512),  # 512x512
    ("ic11", 32),   # 16x16@2x
    ("ic12", 64),   # 32x32@2x
    ("ic13", 256),  # 128x128@2x
    ("ic14", 512),  # 256x256@2x (512 PNG stands in for 512@2x; no 1024 PNG in repo)
]


def build(assets_dir: Path, out_path: Path) -> int:
    chunks: list[bytes] = []
    for icns_type, size in CHUNKS:
        png_path = assets_dir / f"fulgens-{size}.png"
        if not png_path.is_file():
            print(f"warning: missing {png_path}, skipping {icns_type}", file=sys.stderr)
            continue
        png = png_path.read_bytes()
        if not png.startswith(b"\x89PNG\r\n\x1a\n"):
            raise SystemExit(f"{png_path} is not a PNG file")
        chunks.append(icns_type.encode("ascii") + struct.pack(">I", 8 + len(png)) + png)

    if not chunks:
        raise SystemExit(f"no fulgens-<size>.png icons found in {assets_dir}")

    body = b"".join(chunks)
    icns = b"icns" + struct.pack(">I", 8 + len(body)) + body
    out_path.parent.mkdir(parents=True, exist_ok=True)
    out_path.write_bytes(icns)

    # Self-check the container we just wrote.
    data = out_path.read_bytes()
    if data[:4] != b"icns" or struct.unpack(">I", data[4:8])[0] != len(data):
        raise SystemExit("ICNS self-check failed: bad header or length")
    offset = 8
    count = 0
    while offset < len(data):
        length = struct.unpack(">I", data[offset + 4 : offset + 8])[0]
        if length < 8 or offset + length > len(data):
            raise SystemExit("ICNS self-check failed: malformed chunk")
        offset += length
        count += 1
    if offset != len(data):
        raise SystemExit("ICNS self-check failed: trailing bytes")
    print(f"wrote {out_path} ({len(data)} bytes, {count} chunks)")
    return len(data)


def main() -> int:
    root = Path(__file__).resolve().parent.parent
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--assets", type=Path, default=root / "assets")
    parser.add_argument("--out", type=Path, default=root / "assets" / "fulgens.icns")
    args = parser.parse_args()
    build(args.assets, args.out)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
