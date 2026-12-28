# Fulgens CEF engine spike

Standalone, non-shipping spike proving the CEF 158 backend for Fulgens (`cef = =158.1.1`, CEF 158.0.7 / Chromium 158.0.8127.108, Windows x64 MSVC, sandbox on). The shipping app is still the `tao` + `wry` WebView2 build at version `0.1.0`; nothing here changes the root binary yet.

## What this proves

- Native CEF window (Views, Alloy style) with the real Fulgens chrome assets embedded from `src/chrome/` and served by a tiny in-process `127.0.0.1` server.
- Chrome UI renders and sends its real `window.ipc.postMessage` traffic back to Rust (`IPC {"cmd":"ready"}`) through an injected `fetch('/__ipc')` shim.
- Browser → JS execution via `Frame::execute_java_script` (spike snapshot pushed into `window.__fulgens.update`, matching the wry app's snapshot shape).
- Shields-shaped request blocking in `RequestHandler::resource_request_handler` → `ResourceRequestHandler::on_before_resource_load` (returns `ReturnValue::CANCEL`); a `doubleclick.net` image request is cancelled and logged.
- JS-driven cosmetic filter probe removes an injected `.ad` node and reports `removed: true` over IPC.
- `fulgens_cef.exe` accepts the Fulgens `.ico` (via `rcedit --set-icon` on the bundled copy of CEF `bootstrap.exe`); embedded icon id `101` is also compiled into the cdylib resource script.

Observed run (`--use-alloy-style --enable-logging=stderr --v=0`):

```
IPC {"cmd":"ready"}
LOAD_END 200 http://127.0.0.1:<port>/index.html
IPC {"cmd":"spike_cosmetic","removed":true}
SHIELDS_BLOCKED https://doubleclick.net/fulgens-spike-ad.png
IPC {"cmd":"spike_block_test_start"}
```

Screenshot check confirmed the Fulgens tab strip, toolbar, omnibox (`https://example.com/`), Shields snapshot state and a broken-image placeholder where the blocked ad resource was removed.

## Build and run

Requires the CEF 158.0.7 Windows x64 standard archive extracted to a directory with `archive.json` (set as `CEF_PATH`), MSVC Build Tools, CMake, Ninja, and `bundle-cef-app` from `cef-rs` (`cef` crate `build-util`).

```powershell
$env:CEF_PATH = "<cef-dir>"            # contains archive.json, libcef.dll, ...
$env:PATH = "$env:CEF_PATH;$env:PATH"
Set-Location spike\cef
cargo build --lib                       # target dir can be shared via CARGO_TARGET_DIR
bundle-cef-app fulgens_cef -o <bundle-dir>
rcedit-x64.exe <bundle-dir>\fulgens_cef.exe --set-icon ..\..\assets\fulgens.ico
& "<bundle-dir>\fulgens_cef.exe" --use-alloy-style --enable-logging=stderr --v=0
```

`cargo test --lib` runs the host-matching unit test.

## Deliberately not done in this spike

- No multi-tab browser host/host split: the chrome page fills the single CEF view.
- Blocklist and cosmetic removal are ad-hoc, not wired to `fulgens-shields` / adblock-rust.
- Localhost HTTP server + fetch IPC stand in for a custom CEF scheme and process messages.
- No packaging, CI, signing, or installer changes; root `Cargo.toml` only excludes this standalone crate from the workspace.
