# Changelog

Semua perubahan penting Fulgens dicatat di file ini. Format mengikuti
[Keep a Changelog](https://keepachangelog.com/id/1.1.0/) dan [Semantic Versioning](https://semver.org/).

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

[0.3.0-alpha.2]: https://github.com/Giggs1909/fulgens/releases/tag/v0.3.0-alpha.2
[0.3.0-alpha.1]: https://github.com/Giggs1909/fulgens/releases/tag/v0.3.0-alpha.1
