# Fulgens packaging

Everything needed to build, package and release Fulgens desktop builds. Versions in
the build scripts are read from `Cargo.toml`; static manifests in this folder
(winget, Inno Setup, MSIX, Info.plist, Flatpak) carry the release version
(`0.1.0`; MSIX `Identity` stays numeric `0.1.0.0` and `CFBundleVersion` stays
`0.1.0`) and must be kept in sync with `Cargo.toml`. The version is pinned to the
`0.1` line for now; do not bump it until confirmed.

## Layout

| Path | Purpose |
| --- | --- |
| `.github/workflows/ci.yml` | Push/PR CI on Ubuntu, Windows and macOS: `cargo fmt --check`, `clippy -D warnings`, `test`, release build. |
| `.github/workflows/release.yml` | Tag `v*` / manual dispatch: builds Windows zip, macOS universal DMG, Linux tar.gz + deb, raw OS executables (Windows exe + `WebView2Loader.dll`, Linux ELF, macOS Mach-O universal) with `.sha256` sidecars, best-effort CycloneDX SBOM, `SHA256SUMS`, GitHub Release (published as a normal release, `prerelease=false`; alpha/beta label stays in tag and title). |
| `packaging/windows/package.py` | Stages Windows release folder, writes flat forward-slash zip and `.sha256`. Finds `WebView2Loader.dll` in the cargo registry or via `--dll` / `WEBVIEW2_LOADER_DLL`. |
| `packaging/windows/install.ps1` | Per-user installer (no admin): copies files to `%LOCALAPPDATA%\Programs\Fulgens`, Start Menu + optional Desktop shortcut, HKCU uninstall entry. |
| `packaging/windows/uninstall.ps1` | Removes shortcuts, HKCU uninstall entry and install dir; keeps `%APPDATA%\Fulgens` unless `-RemoveData`. |
| `packaging/windows/fulgens.iss` | Inno Setup 6 script (per-user, LZMA2) for `fulgens-<version>-windows-x64-setup.exe`. |
| `packaging/windows/AppxManifest.xml` | MSIX full-trust manifest template (`Giggs1909.Fulgens`), unsigned; scale assets still need generating. |
| `packaging/windows/winget/` | Three winget-pkgs manifests (version, installer, en-US locale), portable zip installer. |
| `packaging/macos/Info.plist` | Bundle metadata for `Fulgens.app` (`com.giggs1909.fulgens`). |
| `packaging/macos/entitlements.plist` | Minimal hardened-runtime entitlements (outbound network). |
| `packaging/macos/build-app.sh` | Assembles `Fulgens.app`, builds `Fulgens.icns` with `iconutil`, codesigns (Developer ID if `MACOS_SIGN_IDENTITY` set, else ad-hoc). |
| `packaging/macos/build-dmg.sh` | Builds compressed DMG with `/Applications` symlink + `.sha256`. |
| `packaging/linux/fulgens.desktop` | Desktop entry (`Network;WebBrowser`, http/https MIME handlers). |
| `packaging/linux/build-tar.sh` | Builds `fulgens-<version>-linux-<x64|arm64>.tar.gz` (+ `.sha256`). |
| `packaging/linux/build-deb.sh` | Builds `fulgens_<version>_<arch>.deb` via `dpkg-deb` (+ `.sha256`). |
| `packaging/linux/flatpak/org.giggs1909.Fulgens.yml` | Flatpak manifest template (freedesktop 24.08 + rust-stable extension). Not built in CI. |
| `scripts/make-icns.py` | Generates `assets/fulgens.icns` from `assets/fulgens-*.png` (stdlib only). |

## Release artifacts

| Platform | Artifact | Notes |
| --- | --- | --- |
| Windows x64 | `fulgens-<version>-windows-x64.zip` + `.zip.sha256` | Flat zip, files at root: `fulgens.exe`, `WebView2Loader.dll`, `README.md`, `LICENSE`, `THIRD_PARTY_NOTICES.md`, `CHANGELOG.md`. |
| Windows x64 (raw) | `fulgens-<version>-windows-x64.exe` + `.sha256`, `fulgens-<version>-windows-x64-WebView2Loader.dll` + `.sha256` | Raw `fulgens.exe` + companion DLL; keep both in the same folder, needs WebView2 Runtime. |
| macOS | `fulgens-<version>-macos-universal.dmg` + `.dmg.sha256` | Universal (`x86_64` + `aarch64`) `Fulgens.app` built in CI. |
| macOS (raw) | `fulgens-<version>-macos-universal` + `.sha256` | Universal Mach-O extracted from ad-hoc-signed `Fulgens.app`; needs `chmod +x`, Gatekeeper quarantine may block (use DMG or allow). |
| Linux x64 | `fulgens-<version>-linux-x64.tar.gz` + `.sha256`, `fulgens_<version>_amd64.deb` + `.sha256` | Tarball root folder `fulgens-<version>-linux-x64/`. |
| Linux x64 (raw) | `fulgens-<version>-linux-x64` + `.sha256` | Raw ELF; needs `chmod +x` + GTK 3 / WebKitGTK 4.1; tar.gz/deb remain the full bundle. |
| All | `SHA256SUMS`, `fulgens-<version>-sbom.cdx.json` | SBOM is best-effort (skipped if `cargo-cyclonedx` fails). `SHA256SUMS` lists the 9 main payload files, excluding itself and `.sha256` sidecars. |

### WebView2Loader.dll (Windows)

`wry` loads the WebView2 loader at runtime. The zip and portable folder must ship
`WebView2Loader.dll` (x64) next to `fulgens.exe`; the matching DLL comes from
`webview2-com-sys-<ver>/x64/WebView2Loader.dll` in the Cargo registry. `package.py`
locates it automatically; for local runs pass `--dll <path>`. The machine also needs
the Microsoft Edge WebView2 Runtime (preinstalled on Windows 11 and current Windows 10).

### Windows local install

The release zip deliberately keeps the 6-file convention and does not bundle the
installer scripts. To install per-user, put `packaging/windows/install.ps1` and
`uninstall.ps1` next to the extracted files (or run
`install.ps1 -SourceDir <extracted folder>`), then:

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File .\install.ps1
# optional: -NoDesktopShortcut, -InstallDir D:\Apps\Fulgens
```

Uninstall via Settings > Apps or `%LOCALAPPDATA%\Programs\Fulgens\uninstall.ps1`
(add `-RemoveData` to also delete `%APPDATA%\Fulgens`).

## Verified locally vs. CI-only

Verified on the Windows dev host (no Docker/Flatpak/Xcode/Android SDK there):

- `scripts/make-icns.py` run and `assets/fulgens.icns` written (header + chunk lengths self-checked).
- `packaging/windows/package.py` run against the local `target/release/fulgens.exe` + registry DLL; flat zip layout and `.sha256` checked.
- `install.ps1` / `uninstall.ps1` syntax-checked and exercised against a temp install dir (Start Menu shortcut + HKCU key created then removed by `uninstall.ps1`).
- YAML/XML syntax of workflows, winget and flatpak manifests, `Info.plist`, entitlements, `AppxManifest.xml`.
- `bash -n` on all shell scripts.

Only runs in GitHub Actions (not executable on this host):

- `ci.yml` matrix and `release.yml` builds for Linux and macOS, universal `lipo`, `iconutil`, `codesign`, `hdiutil`, `dpkg-deb`, `cargo-cyclonedx`, `gh release create`.

## Placeholders and manual steps

- **winget**: the three manifests in `packaging/windows/winget/` are pinned to `0.1.0`; their URLs point at the planned `v0.1.0` release, which has not been published yet. `InstallerSha256` is a placeholder (64 hex zeros). After building/releasing `v0.1.0`, replace it with the hash from `fulgens-0.1.0-windows-x64.zip.sha256` (stored uppercase in the manifest) before submitting to winget-pkgs. Do not bump the manifests until a new version is confirmed.
- **MSIX**: replace `Publisher="CN=Giggs1909"` with the Partner Center publisher CN and generate `Assets\*.png` scale logos from `assets/fulgens-512.png`.
- **Inno Setup**: compile with ISCC 6 locally/elsewhere after staging `dist\`; not compiled in CI.
- **Flatpak**: generate `packaging/linux/flatpak/cargo-sources.json` from `Cargo.lock` (e.g. `flatpak-cargo-generator.py`) before `flatpak-builder`; template not yet built anywhere.
- **macOS signing/notarization**: CI ad-hoc signs by default. Configure `MACOS_SIGN_IDENTITY` (and notarization credentials if wired later) for Developer ID signing; notarization is not faked and must be done with `xcrun notarytool` + `stapler` (commands in `build-app.sh`).
- **AppImage**: not provided yet.

## Current status

- Windows: portable zip + `install.ps1` path verified locally against the source build; no GitHub Release has been published yet. When tag `v0.1.0` is pushed, the release workflow builds and uploads the ZIP, raw OS executables (Windows exe + `WebView2Loader.dll`, Linux ELF, macOS Mach-O universal) and `.sha256` sidecars automatically (18 assets including SBOM and `SHA256SUMS`), with sizes and hashes generated at release time. `build-tar.sh` stages in hidden `.stage-<name>` so the raw Linux ELF does not collide with the tarball staging directory.
- macOS / Linux: bundle scripts and CI jobs written from the tao/wry documented requirements (Linux build deps: `libgtk-3-dev`, `libwebkit2gtk-4.1-dev`), not executed on the Windows dev host.
- Mobile (Android/iOS): native shells are not in this repository yet, so no mobile packages or CI jobs exist.
- Deb `Depends` is kept minimal (`libwebkit2gtk-4.1-0, libgtk-3-0`); check distro-specific package names (e.g. `t64` transitions) before publishing to a repository.

## Linux build dependencies (Ubuntu)

```bash
sudo apt-get update
sudo apt-get install -y --no-install-recommends \
  build-essential pkg-config libgtk-3-dev libwebkit2gtk-4.1-dev
```

Source: `tao-0.38.0/README.md` (Linux: `libgtk-3-dev`) and `wry-0.58.2/README.md`
(Linux/Ubuntu: `libwebkit2gtk-4.1-dev`); WebKitGTK 4.1 dev pulls in
libsoup-3.0 / JavaScriptCoreGTK 4.1 headers. Runtime needs WebKitGTK 4.1 + GTK 3.
