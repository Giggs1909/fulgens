# Fulgens CEF engine spike

Standalone, non-shipping spike proving the CEF 158 backend for Fulgens (`cef = =158.1.1`, CEF 158.0.7 / Chromium 158.0.8127.108, Windows x64 MSVC, sandbox on). The shipping app is still the `tao` + `wry` WebView2 build at version `0.1.0`; nothing here changes the root binary yet.

## What this proves

- Native CEF Views window (Alloy style) hosting the real Fulgens chrome from `src/chrome/` over a custom `fulgens://localhost/*` scheme, with real multi-tab `BrowserView`s for page content.
- Chrome/start assets, `theme.css` (generated from the live `Appearance`) and `fulgens-128.png` are served in-process by the scheme handler; no localhost HTTP server.
- The scheme is registered in every CEF process (`execute_process` gets the app) and `/__ipc` POST bodies are parsed from `Request::post_data()`, so the real `window.ipc.postMessage` traffic from `app.js` reaches Rust and the snapshot is pushed back with `window.__fulgens.update(...)`.
- Layout uses a vertical `BoxLayout` on the window: the chrome view asks for a fixed `81` DIP height via `BrowserViewDelegate::preferred_size`, tab views are `0x0` preferred and `flex = 1`. (Absolute child positioning is not supported in CEF Views.)
- Multi-tab: `new_tab`, `close_tab`, `activate_tab`, `navigate`, `back`, `forward`, `reload`; tab titles/URLs/loading/back-forward come from CEF load + display handlers and are mirrored into the chrome snapshot.
- Shields wired to `fulgens-shields`: `TabResourceRequestHandler::on_before_resource_load` calls `ShieldsRuntime::check_request` and returns `ReturnValue::CANCEL` on a block (`SHIELDS_BLOCKED tab=<id> <url>`); per-site levels via `set_site_level`; cosmetic CSS/scriptlets injected on main-frame load end; list refresh runs on a background thread and reports back with `post_ui`.
- Appearance/IPC commands (in-memory for the spike): `set_theme`, `cycle_theme`, `set_accent`, `set_density`, `set_ui_scale`, `set_tab_style`, `set_monochrome_icons`, `set_reduce_motion`, `set_https_only`, `set_vertical_tabs`, `set_split_view`, `set_panel`, `set_shield_level`, `refresh_shields`.
- `fulgens_cef.exe` in the bundle is CEF's `bootstrap.exe` renamed, with the Fulgens `.ico` applied via `rcedit --set-icon`; icon id `101` is also compiled into the cdylib resource script.

## Build and run

Requires the CEF 158.0.7 Windows x64 **standard** distribution extracted to a directory (set as `CEF_PATH`; it must contain `include/`, `libcef_dll/`, `Release/libcef.dll`, `Resources/`), MSVC Build Tools in an x64 developer environment, Rust, and `bundle-cef-app` built from `cef-rs` with `build-util`.

```powershell
$env:CEF_PATH = "<cef-dir>"
$env:PATH = "$env:CEF_PATH;$env:PATH"
Set-Location spike\cef
cargo build --lib                       # cdylib: target\debug\fulgens_cef.dll
bundle-cef-app fulgens_cef -o <bundle-dir>   # bootstrap exe + dll + libcef + paks + locales
rcedit-x64.exe <bundle-dir>\fulgens_cef.exe --set-icon ..\..\assets\fulgens.ico
& "<bundle-dir>\fulgens_cef.exe" --use-alloy-style --enable-logging=stderr --v=0
```

After rebuilding the cdylib, copy `fulgens_cef.dll` into the bundle; never copy `target\debug\fulgens_cef.exe` over the bundle's bootstrap exe.

`cargo test --lib` runs the unit tests (`input_resolution`, `scheme_paths`, `web_host_only_web`).

## Remote debugging

With `--remote-debugging-port=9222` the DevTools endpoint is the Chromium one (`/json` lists the `index.html` chrome and each tab). If IPv4 port 9222 is taken on the host (e.g. by `adb`), CEF binds `::1` instead: query `http://[::1]:9222/json` and use the returned `webSocketDebuggerUrl`.

## Deliberately not done in this spike

- Not wired into the root Fulgens app, no packaging, signing, CI, or installer changes; root `Cargo.toml` only excludes this standalone crate from the workspace.
- Vertical tabs / split view are snapshot state only; the native chrome strip is always on top.
- Appearance and shield-level changes are in-memory (not persisted to disk).
- Downloads, bookmarks, history, mods and closed-tab lists in the snapshot are placeholders.
- Only Windows x64 is built; macOS/Linux/Android/iOS targets are untouched.
