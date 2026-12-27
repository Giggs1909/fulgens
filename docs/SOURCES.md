# Sumber & Referensi — apa yang dibaca, lisensi, apa yang dipakai

Riset ini dilakukan 26 Desember 2026. Semua angka versi/stars adalah snapshot saat itu dan bisa berubah.

Fulgens adalah proyek **greenfield**: tidak ada basis kode lama yang dilanjutkan. Tabel di bawah adalah
referensi eksternal &mdash; dependency open source berlisensi kompatibel, kandidat engine yang dievaluasi,
dan inspirasi fitur/UX. Tidak ada kode proprietary atau copyleft yang disalin ke repo ini.

## 1. Adblock engine

| Repo / crate | Lisensi | Versi | Dipakai untuk |
| --- | --- | --- | --- |
| [`brave/adblock-rust`](https://github.com/brave/adblock-rust) | MPL-2.0 | crate `adblock` **0.14.0** (crates.io, 22 Des 2026); Rust edition 2024 | **Dependency langsung** `fulgens-shields` sejak hari pertama |

- Workspace: package root `adblock` + member `js` (binding WASM/JS) + `fuzz`.
- Fitur: network blocking, cosmetic filtering, resource replacement, hosts syntax, uBO syntax extensions,
  konversi content-blocking iOS, compile native/WASM.
- Cargo features: default `embedded-domain-resolver`, `full-regex-handling`, `single-thread`;
  opsional `css-validation`, `content-blocking`, `resource-assembler`, `debug-info`.
  `single-thread` membuat `Engine` tidak `Send + Sync` &mdash; lihat `ARCHITECTURE.md` §3.
- API dari `examples/example.rs`:

```rust
let mut fs = FilterSet::new(debug_info);
fs.add_filter_list(rules, ParseOptions::default());
let engine = Engine::new_with_filter_set(fs);
let req = Request::new(url, source_url, "image", "").unwrap();
let res = engine.check_network_request(&req);
```

- Catatan: dukungan utama Adblock Plus syntax (EasyList/EasyPrivacy); uBO didukung sebagai extension,
  paritas penuh belum diuji. Setiap perubahan versi dependency wajib lewat golden test Shields.

## 2. Engine browser (evaluasi)

| Proyek | Lisensi | Status Des 2026 | Kenapa (tidak) dipilih |
| --- | --- | --- | --- |
| [servo/servo](https://github.com/servo/servo) | MPL-2.0 | Aktif; rilis **0.9.0** (11 Des 2026); crate `servo` 0.9.0; embed API `servo::WebView` masih WIP; WebGL+WebGPU; Windows/macOS/Linux/Android/OpenHarmony; GStreamer | Kandidat Track C; belum paritas situs populer (Discord/GitHub) dan API embed belum stabil |
| [versotile-org/verso](https://github.com/versotile-org/verso) | Apache-2.0 | **Archived / tidak dimaintain** | Dilewati |
| [LadybirdBrowser/ladybird](https://github.com/LadybirdBrowser/ladybird) | BSD-2-Clause | Aktif; rilis 2026.52.0; **alpha**; transisi besar ke Rust; Linux/macOS/Windows via WSL2; belum mobile | Belum layak untuk v1; pantau perkembangan |
| [chromium/chromium](https://github.com/chromium/chromium) | BSD-3-Clause | Aktif, C++ | Kompatibilitas & DRM terbaik; berat, Widevine proprietary. Opsi Track B (CEF) |
| WebKit (WKWebView/WebKitGTK) | LGPL-2.1/BSD | Bagian dari OS | Track A untuk macOS/iOS/Linux &mdash; tidak di-vendor |
| WebView2 (Edge) | Proprietary runtime, free redistributable | Bagian dari Windows | Track A untuk Windows |

## 3. UI stack Rust

| Proyek | Lisensi | Versi | Peran |
| --- | --- | --- | --- |
| [tauri-apps/tauri](https://github.com/tauri-apps/tauri) | Apache-2.0 OR MIT | 2.13.1; v3 alpha | Referensi arsitektur webview shell; optional masa depan untuk mobile |
| [tauri-apps/wry](https://github.com/tauri-apps/wry) | MIT OR Apache-2.0 | 0.58.2+ (versi target) | **Dependency**: webview lintas platform |
| [tauri-apps/tao](https://github.com/tauri-apps/tao) | Apache-2.0 OR MIT | 0.38.0 (versi target) | **Dependency**: window & event loop |
| [DioxusLabs/dioxus](https://github.com/DioxusLabs/dioxus) | MIT OR Apache-2.0 | 0.7.12 | Referensi (mobile + WGPU experimental); tidak dipakai v1 |
| [emilk/egui](https://github.com/emilk/egui) | MIT OR Apache-2.0 | 0.38.1 | Alternatif chrome UI native (tidak dipakai; UI web lebih mudah di-style) |
| [gfx-rs/wgpu](https://github.com/gfx-rs/wgpu) | MIT OR Apache-2.0 | 31.0.1 | Fondasi GPU jika nanti butuh compositor sendiri; belum dipakai |

## 4. Download manager (referensi desain, clean-room)

| Proyek | Lisensi | Teknologi | Ide yang dipelajari | Boleh salin kode? |
| --- | --- | --- | --- | --- |
| [GopeedLab/gopeed](https://github.com/GopeedLab/gopeed) | **GPL-3.0** | Go + Flutter | Multi-connection HTTP, HLS `.m3u8`, BitTorrent/magnet/ed2k, FTP, resume/recovery, extension JS + FFmpeg WASM, REST/CLI/MCP | **Tidak** (copyleft) |
| [aria2/aria2](https://github.com/aria2/aria2) | **GPL-2.0** | C++ | Segmented HTTP(S)/FTP/SFTP/BitTorrent/Metalink, resume, JSON-RPC/XML-RPC; rilis terakhir 1.37.0 (Nov 2023) | **Tidak** |
| [agalwood/Motrix](https://github.com/agalwood/Motrix) | **MIT** | Electron 45 + React + TS | Core terpisah, protokol MDXP (JSON-RPC 2.0), torrent via `@motrix/torrent`; v2.7.2 "Motrix Turbo" | Konsep boleh; kode Electron tidak relevan |
| IDM / FDM | Proprietary | Closed | Dynamic segmentation, browser handoff, site grabber, media capture | **Tidak** (proprietary) |

## 5. Filter list (runtime, tidak dibundel)

| List | Lisensi (cek upstream saat integrasi) | Catatan |
| --- | --- | --- |
| EasyList | GPLv3 / CC BY-SA 3.0 (dual) | Umum untuk ads |
| EasyPrivacy | GPLv3 / CC BY-SA 3.0 (dual) | Tracking |
| uBlock Origin filters | GPLv3 | Banyak syntax extension & scriptlet |
| Brave-specific lists | MPL-2.0 (umumnya) | Perlu verifikasi per file |

Keputusan: list diunduh saat runtime dari sumber resmi, metadata ETag/Last-Modified disimpan;
installer tidak membundel file list GPL.

## 6. Inspirasi fitur (dokumen/UX saja, tanpa kode proprietary)

- [Brave](https://github.com/brave/brave-browser) (MPL-2.0): Shields UX, list updater, fingerprint farbling (nanti),
  privat default. Brave Core adalah fork Chromium; kita tidak mengambilnya untuk Track A.
- Firefox (MPL-2.0): reader mode, containers, Fluent i18n, HTTPS-only, about pages.
- Tor Browser: security levels, privacy defaults, optional Tor routing (Arti di Rust bila nanti).
- Chromium (BSD-3): omnibox, tab search, DevTools protocol.
- Microsoft Edge / Vivaldi / Arc / Zen / Safari: ID pola UX (vertical tabs, workspaces, sleeping tabs,
  command palette, spaces). Kode proprietary &mdash; tidak diambil.

## 7. Referensi distribusi

- Microsoft Store MSIX / Azure Artifact Signing / Authenticode / SmartScreen docs.
- Apple: Developer ID, notarization (`notarytool`), App Store Review Guidelines (2.5.6 untuk browser engines),
  TestFlight.
- Google Play: App Bundle, Play App Signing, target API level requirements, Data Safety.
- Flathub / Flatpak docs, Snapcraft, AppImage, winget-pkgs, AUR.

## 8. Yang tidak diambil

- Source code proprietary (Chrome/Edge/IDM/FDM dan sejenisnya).
- Kode GPL-3.0/GPL-2.0 dari Gopeed/aria2.
- List filter GPL yang dibundel ke installer.
- Kode dari repo yang archived/tanpa lisensi jelas.

## 9. Kepatuhan lisensi

- Repo ini dan turunannya: **MPL-2.0** (lihat `LICENSE`).
- Dependency Rust diumumkan di `THIRD_PARTY_NOTICES.md` + file NOTICE masing-masing crate lewat
  `cargo about`/`cargo deny` saat rilis.
- Setiap rilis menyertakan SBOM CycloneDX dan daftar SHA-256.
- Kontribusi pihak ketiga wajib menyertakan lisensi kompatibel MPL-2.0.
