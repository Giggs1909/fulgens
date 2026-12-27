# Changelog

Semua perubahan penting Fulgens dicatat di file ini. Format mengikuti
[Keep a Changelog](https://keepachangelog.com/id/1.1.0/) dan [Semantic Versioning](https://semver.org/).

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

[0.3.0-alpha.1]: https://github.com/Giggs1909/fulgens/releases/tag/v0.3.0-alpha.1
