# Changelog

Semua perubahan penting Fulgens dicatat di file ini. Format mengikuti
[Keep a Changelog](https://keepachangelog.com/id/1.1.0/) dan [Semantic Versioning](https://semver.org/).

## [0.3.0-alpha.3] - 2026-12-27

Chrome jadi jauh lebih bisa dipakai (command palette, saran omnibox, find-in-page, buka lagi tab tertutup,
chrome responsif sampai 480 px), plus CI dan pipeline paket desktop 3 OS.

### Added

- **Command palette** (`Ctrl/Cmd+K`): 20 aksi (tab, navigasi, shield, panel, tema, zoom, print, DevTools,
  hapus data, dll.) + tab yang terbuka + halaman dari bookmarks/history, bisa dicari dan dinavigasi keyboard.
- **Saran omnibox**: dari history dan bookmarks, keyboard-navigable, tampil sebagai shelf di dalam bar chrome
  81 px karena WebView halaman mulai di bawah bar.
- **Find-in-page bar** (`Ctrl/Cmd+F`): memakai `window.find` lewat command `{ "cmd": "find_in_page" }`,
  dengan navigasi maju/mundur dan pencarian berikutnya.
- **Reopen closed tab** (`Ctrl/Cmd+Shift+T`): stack in-memory newest-first, dibatasi 25 entri; snapshot chrome
  mengirim field `closed`.
- **Download row "Copy URL"**: tombol menyalin URL download langsung dari baris di panel Downloads.
- **Shortcut keyboard**: yang lama dipertahankan, ditambah `Ctrl/Cmd+D` (bookmark), `Ctrl/Cmd+Shift+Z`
  (tidurkan tab), dan aksi lain di command palette.
- **Chrome responsif**: aturan kompak di &le;720 px, &le;520 px, dan &le;480 px; semua kontrol tetap
  terjangkau dan tidak ada tombol toolbar yang disembunyikan.
- **Tes baru (root)**: `push_closed_tab`, `find_in_page_script`, parsing command, dan `I18N_KEYS`. Total tes
  workspace: `fulgens` 29, `fulgens-core` 16, `fulgens-download` 32 + 2 doctest, `fulgens-shields` 21 + 1 doctest.
- **`scripts/make-icns.py`**: generator `assets/fulgens.icns` (stdlib) dari PNG yang sudah ada.

### Changed

- Versi dinaikkan ke `0.3.0-alpha.3`.
- `MIN_WIDTH` diturunkan: 720 &rarr; 480 px.
- IPC command baru: `reopen_tab` dan `find_in_page { text, forward }` (`forward` default `true`); snapshot
  chrome mendapat field `closed`.
- i18n naik dari 81 ke 113 key Fluent di `locales/en/main.txt` dan `locales/id/main.txt`.

### CI & distribusi

- **`.github/workflows/ci.yml`**: matrix Ubuntu/Windows/macOS &mdash; `cargo fmt --check`,
  `clippy -D warnings`, `test`, dan build release.
- **`.github/workflows/release.yml`**: dipicu tag `v*` (juga manual); build ZIP Windows flat + `WebView2Loader.dll`,
  macOS universal `Fulgens.app` + DMG, Linux `.tar.gz` + `.deb`, SBOM CycloneDX best-effort, `SHA256SUMS`, dan
  GitHub Release dengan flag prerelease otomatis untuk `-alpha`/`-beta`/`-rc`.
- **`packaging/windows/`**: `package.py`, `install.ps1`/`uninstall.ps1` per-user, `fulgens.iss` (Inno Setup),
  `AppxManifest.xml` (template MSIX), dan `winget/` (3 manifest, hash masih placeholder).
- **`packaging/macos/`**: `Info.plist`, `entitlements.plist`, `build-app.sh`, `build-dmg.sh`.
- **`packaging/linux/`**: `fulgens.desktop`, `build-tar.sh`, `build-deb.sh`, template Flatpak
  `flatpak/org.giggs1909.Fulgens.yml`.
- **`packaging/README.md`** dan `assets/fulgens.icns` (dibuat `scripts/make-icns.py`).
- Windows terverifikasi lokal (packaging zip, install/uninstall per-user); skrip CI macOS/Linux masih template dan
  belum diverifikasi di host Windows.

### Known gaps

- Belum ada shell/paket native Android atau iOS (tidak ada `android/`/`ios/`, release workflow tanpa job mobile).
- Signing/notarization desktop belum dilakukan; build dev tidak ditandatangani dan belum ada distribusi resmi
  (MSIX, Flatpak, AppImage, winget dengan hash asli).
- Skrip build macOS/Linux di CI belum diverifikasi lokal; hanya Windows yang ter-build dan terverifikasi di host ini.
- Vertical tabs, tab groups, workspaces, split view, reader mode, screenshot, dan toggle HTTPS-only belum ada.
- Auto-update bertanda tangan (Ed25519) dan history SQLite FTS belum ada; history masih di `library.json` dengan
  batas 200 entri.
- Intersep jaringan masih Windows/WebView2 saja; injeksi cosmetic berjalan setelah load (`PageLoadEvent::Finished`);
  `$redirect`/`$removeparam` belum diterapkan.
- `DownloadEngine` masih belum punya API hapus task; tombol remove di panel Downloads hanya menyembunyikan entri.

## [0.3.0-alpha.2] - 2026-12-27

Intersep request jaringan WebView2 dan injeksi cosmetic filter sekarang tersambung ke runtime Shields.

### Added

- **Intersep request jaringan (Windows/WebView2)**: tiap tab WebView mendaftarkan handler `WebResourceRequested`
  (filter `*`, semua resource context) lewat `WebViewExtWindows::webview()` / `environment()` dan `webview2-com` 0.39.
  Request `http(s)` dicek ke `ShieldsRuntime::check_request(url, page_url, request_type, method)` dengan level
  efektif per-situs; yang diblokir dijawab `403 Forbidden` kosong. Resource context WebView2 dipetakan ke tipe
  request: document&rarr;`document`, stylesheet&rarr;`stylesheet`, image&rarr;`image`, media&rarr;`media`,
  font&rarr;`font`, script&rarr;`script`, XHR/fetch/EventSource&rarr;`xhr`, websocket&rarr;`websocket`, ping&rarr;`ping`,
  CSP report&rarr;`csp_report`, sisanya&rarr;`other`. URL internal `fulgens://` (`http(s)://fulgens.*`) dilewati.
  URL halaman tab dilacak dari event navigasi dan dibagikan ke handler. Counter blocked naik di
  `ShieldsRuntime::check_request`; selama panel Shields terbuka, snapshot di-refresh live (throttle ~250 ms).
- **Injeksi cosmetic filter (semua platform)**: saat `PageLoadEvent::Finished`, untuk halaman `http(s)` shell
  mengambil `ShieldsRuntime::cosmetic_resources(page_url)` lalu menyuntik lewat `evaluate_script`:
  `<style id="__fulgens_cosmetic">` berisi satu rule `selector { display: none !important; }` per hide selector,
  plus scriptlet yang dibungkus `try{...}catch(e){}`. Jumlah cosmetic hide dicatat runtime.
- **Shields runtime bersama**: `Arc<Mutex<ShieldsRuntime>>` dipakai bersama oleh app shell dan handler request tab;
  saat refresh background mengganti runtime dengan yang baru, request berikutnya langsung memakai daftar/policy baru.
- **Tes baru**: pemetaan resource context ke tipe request dan builder script cosmetic.
- **Dependency baru (Windows-only)**: `webview2-com = "0.39"`, `windows = "0.62"` (fitur `Win32_System_Com`).

### Changed

- Versi dinaikkan ke `0.3.0-alpha.2`.

### Known gaps

- Intersep request jaringan baru jalan di Windows (WebView2); content-rule list WKWebView (macOS/iOS) dan
  intersep WebKitGTK (Linux) belum tersambung.
- Injeksi cosmetic berjalan setelah halaman selesai dimuat (`PageLoadEvent::Finished`), belum di document-start /
  sebelum paint pertama; CSP halaman bisa memengaruhi injeksi `<style>` inline.
- Request dokumen (termasuk iframe document yang dilaporkan WebView2) dipetakan ke `document`, jadi exempt
  `document` di level Standard ikut berlaku untuknya. Keputusan `$redirect` / `$removeparam`
  (`ShieldDecision.redirect` / `rewritten_url`) belum diterapkan &mdash; baru blocking.
- `DownloadEngine` masih belum punya API hapus task; tombol remove di panel Downloads hanya menyembunyikan entri.
- Build Windows memakai toolchain GNU dan butuh `WebView2Loader.dll` di samping `fulgens.exe` (disertakan di ZIP release).
- Signing/notarization, auto-update, MSIX/AAB/IPA, dan paket Android/iOS belum ada.

## [0.3.0-alpha.1] - 2026-12-27

Rilis alpha pertama yang bisa dipakai: shell desktop, Shields runtime, TurboDL, dan panel chrome lengkap.

### Added

- **Shell desktop** (`src/main.rs`): window `tao` + chrome `wry`/`WebView` + satu child WebView per tab,
  restore sesi dari `session.json`, omnibox (URL, pencarian DuckDuckGo, skema internal `fulgens://`),
  tab baru/tutup/pindah, back/forward/reload, 3 tema (Dark/Light/AMOLED) yang disimpan ke config.
- **Panel chrome** (`src/chrome/`): overlay full-window untuk **Shields**, **Downloads**, **Library**
  (bookmarks + history, persist ke `library.json`), dan **Settings** (tema, zoom 50&ndash;300%, print,
  DevTools, tidurkan tab, tutup tab, clear browsing data).
- **Shields runtime** (`crates/fulgens-shields/src/runtime.rs`): `ShieldsRuntime` di atas `adblock-rust`
  dengan EasyList + EasyPrivacy (uBO/AdGuard opsional), cache daftar di disk, refresh HTTP kondisional di
  thread background, policy level per-situs (off/relaxed/standard/strict) di `shields/policy.json`, dan
  statistik runtime (blocked, lists, last updated).
- **TurboDL** (`crates/fulgens-download/src/engine.rs`): `DownloadEngine` dengan unduhan multi-koneksi
  HTTP Range, resume dari file `.part`, retry, journal state di `<data>/turbo-dl`, output ke
  `<data>/downloads`, dan ticker UI 600 ms untuk progres.
- **i18n**: 81 key Fluent untuk `en` dan `id`; snapshot chrome mengirim `strings`, dan `i18n.json`
  tersedia di protokol internal.
- **Brand**: ikon red panda transparan (16&ndash;512 PNG, ICO, SVG).
- **Docs**: README status alpha, catatan arsitektur di `docs/`.

### Changed

- Proyek di-rename menjadi **Fulgens** (crate, paket, data dir `%APPDATA%\Fulgens`, env
  `FULGENS_DATA_DIR`, protokol `fulgens`, README, docs, aset).
- Locale Fluent dipindah ke `locales/{en,id}/main.txt` agar tidak muncul di statistik bahasa GitHub.

### Known gaps

- Intersep request jaringan di level WebView belum tersambung ke `ShieldsRuntime::check_request`; panel
  Shields saat ini menampilkan statistik runtime dan mengatur level per-situs.
- Injeksi cosmetic (`cosmetic_css` / script) belum dipasang ke halaman.
- `DownloadEngine` belum punya API hapus task; tombol remove di panel hanya menyembunyikan entri.
- Build Windows memakai toolchain GNU dan butuh `WebView2Loader.dll` di samping `fulgens.exe`.
- Signing, notarization, auto-update, dan paket Android/iOS belum ada.

[0.3.0-alpha.3]: https://github.com/Giggs1909/fulgens/releases/tag/v0.3.0-alpha.3
[0.3.0-alpha.2]: https://github.com/Giggs1909/fulgens/releases/tag/v0.3.0-alpha.2
[0.3.0-alpha.1]: https://github.com/Giggs1909/fulgens/releases/tag/v0.3.0-alpha.1
