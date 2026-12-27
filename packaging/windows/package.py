#!/usr/bin/env python3
"""Stage and package Fulgens for Windows x64.

Creates:
  <out-dir>/fulgens-<version>-windows-x64/            portable folder (flat files)
  <out-dir>/fulgens-<version>-windows-x64.zip         flat zip, forward-slash paths, files at zip root
  <out-dir>/fulgens-<version>-windows-x64.zip.sha256  "<sha256>  <zip name>\n"

The WebView2Loader.dll that matches webview2-com-sys is located automatically in the
Cargo registry unless --dll or WEBVIEW2_LOADER_DLL is provided.
"""

from __future__ import annotations

import argparse
import hashlib
import os
import shutil
import sys
import zipfile
from pathlib import Path

DOC_FILES = ["README.md", "LICENSE", "THIRD_PARTY_NOTICES.md", "CHANGELOG.md"]


def find_webview2_dll(explicit: str | None) -> Path:
    if explicit:
        path = Path(explicit)
        if not path.is_file():
            raise SystemExit(f"WebView2Loader.dll not found at --dll path: {path}")
        return path

    env_dll = os.environ.get("WEBVIEW2_LOADER_DLL")
    if env_dll:
        path = Path(env_dll)
        if not path.is_file():
            raise SystemExit(f"WebView2Loader.dll not found at WEBVIEW2_LOADER_DLL: {path}")
        return path

    cargo_home = os.environ.get("CARGO_HOME")
    registry_roots = []
    if cargo_home:
        registry_roots.append(Path(cargo_home) / "registry" / "src")
    registry_roots.append(Path.home() / ".cargo" / "registry" / "src")

    candidates: list[Path] = []
    for root in registry_roots:
        if root.is_dir():
            candidates.extend(root.glob("*/webview2-com-sys-*/x64/WebView2Loader.dll"))
    if not candidates:
        raise SystemExit(
            "WebView2Loader.dll not found under "
            + ", ".join(str(r) for r in registry_roots)
            + " (looked for */webview2-com-sys-*/x64/WebView2Loader.dll). "
            "Pass --dll or set WEBVIEW2_LOADER_DLL."
        )
    # Newest cached webview2-com-sys copy wins if several are present.
    candidates.sort(key=lambda p: (p.stat().st_mtime, p.parts[-3]), reverse=True)
    return candidates[0]


def sha256_file(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as fh:
        for block in iter(lambda: fh.read(1024 * 1024), b""):
            digest.update(block)
    return digest.hexdigest()


def main() -> int:
    root = Path(__file__).resolve().parent.parent.parent
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--version", required=True, help="Release version, e.g. 0.3.0-alpha.7")
    parser.add_argument("--binary", type=Path, default=root / "target" / "release" / "fulgens.exe")
    parser.add_argument("--dll", default=None, help="Path to WebView2Loader.dll")
    parser.add_argument("--out-dir", type=Path, default=root / "dist")
    args = parser.parse_args()

    binary = args.binary.resolve()
    if not binary.is_file():
        raise SystemExit(f"binary not found: {binary} (run `cargo build --release` first)")
    dll = find_webview2_dll(args.dll).resolve()
    for doc in DOC_FILES:
        if not (root / doc).is_file():
            raise SystemExit(f"required release file missing: {root / doc}")

    name = f"fulgens-{args.version}-windows-x64"
    out_dir = args.out_dir.resolve()
    stage = out_dir / name
    if stage.exists():
        shutil.rmtree(stage)
    stage.mkdir(parents=True)

    files = [("fulgens.exe", binary), ("WebView2Loader.dll", dll)]
    files += [(doc, root / doc) for doc in DOC_FILES]
    for arcname, src in files:
        shutil.copy2(src, stage / arcname)

    zip_path = out_dir / f"{name}.zip"
    with zipfile.ZipFile(zip_path, "w", compression=zipfile.ZIP_DEFLATED, compresslevel=9) as zf:
        for arcname, _src in files:
            # Arcname is a bare filename, so zip entries always use flat forward-slash names.
            zf.write(stage / arcname, arcname=arcname.replace("\\", "/"))

    digest = sha256_file(zip_path)
    sha_path = out_dir / f"{name}.zip.sha256"
    sha_path.write_text(f"{digest}  {zip_path.name}\n", encoding="ascii", newline="\n")

    # Self-check: flat entries, forward slashes only, expected files present.
    with zipfile.ZipFile(zip_path) as zf:
        names = zf.namelist()
    expected = [arcname for arcname, _ in files]
    if names != expected or any("/" in n or "\\" in n for n in names):
        raise SystemExit(f"zip layout self-check failed: {names}")

    print(f"staged: {stage}")
    print(f"zip:    {zip_path}")
    print(f"sha256: {digest}")
    print(f"dll:    {dll}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
