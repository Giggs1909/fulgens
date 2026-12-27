# Changelog

Semua perubahan penting Fulgens dicatat di file ini. Format mengikuti
[Keep a Changelog](https://keepachangelog.com/id/1.1.0/) dan [Semantic Versioning](https://semver.org/).

## [0.1.0] - 2026-12-27

Baseline pertama lini versi `0.1` yang dipatok di repo ini: browser desktop Rust dengan shell
`tao`/`wry`, Shields berbasis engine Brave `adblock-rust` yang di-vendor, TurboDL, Mods web yang
ditulis ulang, UI magnetik, i18n, dan pipeline paket desktop. Belum ada GitHub Release yang
diterbitkan untuk versi ini; artefak dan hash akan dibuat Release workflow saat tag `v0.1.0`
dipublikasikan.

### Added

- **Shell desktop** (`src/main.rs`): window `tao` + chrome `wry`/WebView dengan satu child WebView
  per tab, restore sesi (`session.json`), omnibox (URL, pencarian DuckDuckGo, saran dari
  history/bookmarks, skema internal `fulgens://`), tab baru/tutup/pindah, reopen closed tab,
  back/forward/reload, find-in-page, tema Dark/Light/AMOLED tersimpan di config, dan lebar minimum
  window 480 px.
- **Config schema v2 & kustomisasi tampilan**: `Config` sekarang `schema_version: 2` dengan migrasi
  otomatis v1→v2 di memori (file lama tidak ditimpa sampai disimpan), `deny_unknown_fields`, validasi
  ketat, dan penolakan menimpa config versi lebih baru. `appearance` menyimpan `theme`, `accent`
  (`#RRGGBB` kustom; hover/pressed diturunkan lewat CSS `color-mix`), `density`
  (`compact`/`comfortable`/`spacious`), `ui_scale` 90–150% (bounds chrome ikut diskalakan + CSS zoom),
  `tab_style` (`rounded`/`square`/`pill`), `monochrome_icons`, dan `reduce_motion`; semua punya kontrol
  di kartu Settings "Appearance" dan tersimpan ke config.
- **Ikon aplikasi Windows**: `build.rs` menanam `assets/fulgens.ico` sebagai resource PE (7 ukuran,
  32bpp) dan `src/main.rs` memakai `WindowBuilderExtWindows::with_taskbar_icon` (256 px) plus
  `with_window_icon` (32 px) sehingga ikon muncul di taskbar/Explorer/Task Manager, bukan ikon default.
- **Chrome UI**: panel overlay **Shields** (badge jumlah request diblokir, statistik, level
  Off/Relaxed/Standard/Strict, tombol Refresh lists + status, tombol Zap element + hint),
  **Downloads** (koneksi paralel per-download 1/2/4/8/16, Paste URL, speed/ETA/connections live,
  Copy URL), **Library** (bookmarks + history), dan **Settings** (tema, zoom, print, DevTools,
  tidurkan/tutup tab, hapus data, HTTPS-only, vertical tabs, split view, limit kecepatan global,
  kartu Mods). Ditambah command palette 23 aksi, reader mode, dan chrome responsif sampai 480 px.
- **Brave adblock engine di repo**: source crate `adblock` 0.14.0 (upstream
  `https://github.com/brave/adblock-rust/`, commit `c69c8156e8eaa3bdf66545127e3c1915fe7dd7a9`,
  lisensi MPL-2.0) di-vendor di `vendor/adblock-rust/`, di-exclude dari Cargo workspace, dan
  ditautkan `crates/fulgens-shields/Cargo.toml` lewat path dependency. Provenance dan catatan
  update ada di `vendor/adblock-rust/FULGENS-VENDOR.md`.
- **Shields runtime** (`crates/fulgens-shields`): daftar default aktif EasyList + EasyPrivacy +
  uBlock Origin filters (AdGuard Base opsional). Refresh HTTP di background saat startup jika daftar
  remote enabled belum ada cache, belum pernah di-fetch, atau lebih tua dari
  `DEFAULT_REFRESH_AGE_SECS` (86.400 dtk), timer periodik 6 jam, kegagalan fetch dilog per-list,
  daftar lokal tanpa URL dilewati. Policy level per-situs di `shields/policy.json` dan list
  `custom` ("Custom filters", `lists/list-custom.txt`) dengan `append_custom_rule` (satu baris,
  maks. 1.024 byte, dedupe, rebuild engine).
- **Intersep jaringan & cosmetic (Windows/WebView2)**: request guard `WebResourceRequested`
  dipasang sebelum navigasi pertama (WebView dibangun tanpa `.with_url`, initialization script + IPC
  zapper dipasang lebih dulu, lalu `load_url`); request yang diblokir dijawab `403`, `fulgens://`
  dilewati, counter blocked naik dan panel Shields refresh live. Cosmetic/scriptlet disuntik lewat
  initialization script sebelum script halaman dan di-re-inject saat `PageLoadEvent::Finished`,
  `ShieldsRefreshed`, perubahan Mod, dan zapper.
- **Zapper elemen**: tombol `#shields-zap` mengirim `{"cmd":"start_zapper"}`; `src/zapper.js`
  menyuntik overlay picker (highlight box + label selector) ke tab aktif, klik mengirim IPC
  `fulgens-zap:<selector>`, Esc membatalkan. Shell memvalidasi selector (maks. 300 karakter, tanpa
  CR/LF/NUL), menambah `<host>##<selector>` ke custom list, lalu re-inject cosmetic ke semua tab.
- **YouTube adblock**: `src/youtube_adblock.js` hanya aktif di host `youtube.com`/subdomain/
  `youtu.be`; membersihkan `adPlacements`, `playerAds`, `adSlots`, `adBreakHeartbeatParams`,
  `adParams`, `adBreakParams` dari `ytInitialPlayerResponse`/`ytInitialData` dan response
  fetch/XHR `/youtubei/v1/player|next`, menyembunyikan selector iklan, serta mute/seek/klik tombol
  skip saat iklan diputar.
- **Mods web gaya Morphe/Xposed (ditulis ulang)**: `src/mods.rs` (`ModsRuntime`, `ModView`)
  memuat/menyimpan toggle di `<data>/mods.json` (default semua aktif) dan menghasilkan script
  per-URL; efek memakai atribut `data-fulgens-*` di `<html>` sehingga toggle off langsung
  menonaktifkan efek saat re-inject. Tiga mod bawaan: `spotify-web` (sembunyikan/mute/skip iklan +
  upsell di `open.spotify.com`), `instaeclipse-web` (sembunyikan post/story sponsored & suggested,
  longgarkan copy/context menu di `instagram.com`), dan `nexalloy-web` (unlock copy/select/context
  menu di semua situs). Command IPC `{"cmd":"set_mod_enabled","id":"...","enabled":bool}` dan kartu
  "Mods" di Settings.
- **TurboDL** (`crates/fulgens-download`): `DownloadEngine` unduhan multi-koneksi HTTP Range
  (default 8, clamp `1..=16`) dengan resume `.part`, retry, journal di `<data>/downloads/dl`, output
  `<data>/downloads` atau `downloads.directory` (relatif di-anchor ke data dir), ticker UI 600 ms,
  dan limit kecepatan global (`speed_limit_kbps`, clamp
  `0..=1_048_576`, disimpan ke config).
- **HTTPS-only & reader mode**: `privacy.https_only` (default `true`) di-upgrade lewat
  `apply_https_only` di `navigate`/`create_tab`; reader mode (`{"cmd":"reader_mode"}`) menyuntik
  overlay `#__fulgens_reader` + `<style id="__fulgens_reader_style">` yang bisa di-toggle,
  meng-clone `article`/`main`/`body`, membuang elemen non-konten dan atribut berbahaya, kolom baca
  680 px, `Esc` menutup.
- **Vertical tabs & split view**: `tabs.vertical_tabs` (sidebar kiri 240 px, maks. 50% lebar
  window, lewat `layout_rects`/`relayout`) dan `tabs.split_view` (tab aktif kiri, tab berikutnya
  wrap di kanan dengan gap 1 px lewat `split_content_rects`/`split_pair`, fallback satu pane jika
  tab < 2); keduanya punya switch di Settings dan aksi command palette.
- **i18n**: 152 key Fluent di `locales/en/main.txt` dan `locales/id/main.txt`, locale `en` + `id`,
  disajikan lewat `fulgens://localhost/i18n.json` dan snapshot chrome.
- **Brand & docs**: ikon red panda transparan (PNG 16–512, ICO, ICNS, SVG), README, docs
  arsitektur/roadmap/distribusi, dan `THIRD_PARTY_NOTICES.md`.
- **Packaging & CI**: `.github/workflows/ci.yml` (matrix Ubuntu/Windows/macOS: `cargo fmt --check`,
  `clippy -D warnings`, test, build release) dan `.github/workflows/release.yml` (tag `v*`: ZIP
  Windows flat + `WebView2Loader.dll`, DMG macOS universal, tar.gz + `.deb` Linux, raw executable
  Windows/Linux/macOS + sidecar `.sha256`, SBOM CycloneDX best-effort, `SHA256SUMS`, GitHub
  Release). Manifest statis di repo (`winget`, Inno Setup, MSIX, `Info.plist`, Flatpak) dipatok ke
  `0.1.0` (MSIX `0.1.0.0`); `InstallerSha256` winget masih placeholder yang harus diisi dari hash
  ZIP rilis `v0.1.0` sebelum submit ke winget-pkgs.
- **Tes lokal**: `fulgens` 44, `fulgens-core` 22, `fulgens-download` 32 + 2 doctest,
  `fulgens-shields` 23 + 1 doctest; `fmt --check`, `clippy -D warnings`, dan `node --check`
  (`app.js`, `zapper.js`, `youtube_adblock.js`) bersih.

### Changed

- **Versi dipatok ke `0.1.0`**: `Cargo.toml`, `Cargo.lock`, dan seluruh manifest statis
  diselaraskan ke `0.1.0`; riwayat changelog di-reset ke baseline lini `0.1` ini. Tidak ada rilis
  GitHub yang dipublikasikan untuk versi ini dan versi tidak di-bump sampai user mengonfirmasi.

### Known gaps

- **Engine masih WebView2/WKWebView/WebKitGTK**: belum ada migrasi ke CEF/Chromium native; GPU
  acceleration berasal dari kompositor webview. Kustomisasi tampilan (accent/density/scale/tab
  style/ikon monokrom) baru diverifikasi lewat unit test + `node --check`, belum dites visual.
- **Belum ada rilis publik `v0.1.0`**: repo belum menerbitkan GitHub Release/tag untuk `0.1.0`;
  artefak, ukuran, dan hash akan dihasilkan Release workflow saat tag `v0.1.0` dibuat.
- **Native Xposed/LSPosed tidak bisa jalan di desktop WebView2**: tidak ada runtime hook native
  Android/iOS di repo ini. Mods yang tersedia hanya tweak web yang disuntikkan ke halaman, sehingga
  tidak meng-hook proses aplikasi native Spotify/Instagram.
- **Intersep jaringan tetap Windows/WebView2 saja**; build macOS/Linux (WKWebView/WebKitGTK) belum
  memblokir request jaringan. `$redirect`/`$removeparam` belum diterapkan.
- Selector/cosmetic yang disuntikkan setelah load bisa melewatkan elemen dinamis paling awal; Mod
  web bergantung pada struktur DOM situs target yang bisa berubah.
- **HTTPS-only** belum menulis ulang klik link in-page (TabNav); reader mode memakai `<style>`
  inline yang bisa diblokir CSP ketat (`style-src`).
- **Vertical tabs/split view, UI zapper/Mods, dan panel baru** baru diverifikasi lewat unit test +
  pengecekan statis, belum dites visual di WebView sungguhan.
- Masih belum: tab groups/workspaces, screenshot, history SQLite FTS (masih `library.json`, batas
  200 entri), signed auto-update (Ed25519), signing/notarization, MSIX/Flatpak/AppImage terbit,
  rilis winget resmi, dan shell/paket Android/iOS.
- `DownloadEngine` belum punya API hapus task (remove di UI hanya menyembunyikan entri);
  `build-tar.sh` sudah memakai staging `.stage-<name>` agar tidak menabrak file raw.
- Artefak macOS/Linux dibangun CI dan belum pernah dijalankan langsung di mesinnya; build Windows
  memakai toolchain GNU dan butuh `WebView2Loader.dll` di samping `fulgens.exe` plus WebView2
  Runtime.
