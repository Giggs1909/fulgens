<div align="center">
  <img src="assets/fulgens-512.png" alt="Fulgens" width="132" height="132">
  <h1>Fulgens</h1>
  <p><strong>Browser Rust yang ringan, cepat, dan punya cakar.</strong><br>
  Shields di semua OS &middot; TurboDL &middot; UI magnetik yang tenang &middot; 5 OS.</p>
</div>

> **Status: alpha (`v0.3.0-alpha.2`).** Fulgens dibangun **dari nol** sebagai proyek Rust baru di repo
> `Giggs1909/fulgens` &mdash; tidak ada basis kode lama yang di-fork atau diimpor. Shell desktop, Shields
> runtime, TurboDL download engine, dan panel chrome sudah jalan; lihat [Status](#status-v030-alpha2).

## Status v0.3.0-alpha.2

| Area | Kondisi |
| --- | --- |
| **Shell desktop** (`tao` + `wry`) | Jalan: 1 window, chrome WebView + 1 child WebView per tab, restore sesi (`session.json`), omnibox (URL / pencarian DuckDuckGo), tab baru/tutup/pindah, back/forward/reload, tema Dark/Light/AMOLED tersimpan di config |
| **Chrome UI** | Toolbar + 4 panel: **Shields**, **Downloads**, **Library** (bookmarks + history di `library.json`), **Settings** (tema, zoom 50&ndash;300%, print, DevTools, tidurkan tab, tutup tab, hapus data penjelajahan) |
| **Shields runtime** (`fulgens-shields`) | EasyList + EasyPrivacy dari cache/refresh HTTP di background, policy per-situs Off/Relaxed/Standard/Strict (`shields/policy.json`), statistik blocked/lists/updated di panel. **Intersep jaringan (Windows/WebView2)**: tiap tab pasang handler `WebResourceRequested` (semua resource context) &mdash; request `http(s)` dicek lewat `ShieldsRuntime::check_request` dengan level efektif per-situs, yang diblokir dijawab `403 Forbidden` kosong, URL internal `fulgens://` dilewati; counter blocked naik dan panel Shields refresh live selama terbuka (throttle ~250 ms). **Cosmetic (semua platform)**: saat `PageLoadEvent::Finished`, halaman `http(s)` disuntik `<style id="__fulgens_cosmetic">` (satu rule `selector { display: none !important; }` per hide selector) + scriptlet dalam `try/catch`. **Belum**: intersep jaringan di WKWebView (macOS/iOS) dan WebKitGTK (Linux) &mdash; baru Windows; cosmetic masih setelah load (belum before-paint); `$redirect`/`$removeparam` belum diterapkan &mdash; baru blocking |
| **TurboDL** (`fulgens-download`) | `DownloadEngine` multi-koneksi + Range + resume + retry + journal di `<data>/turbo-dl`, target `<data>/downloads`; panel Downloads: tambah URL http(s), pause/resume/cancel, remove (UI-only, engine belum punya API hapus), buka folder, progres via ticker 600 ms |
| **i18n** | Fluent 81 key, locale `en` + `id`, di-serve lewat `fulgens://localhost/i18n.json` dan snapshot chrome |
| **Distribusi** | Build GNU Windows (`x86_64-pc-windows-gnu`) butuh `WebView2Loader.dll` di samping `fulgens.exe` (disertakan di ZIP release). Signing/notarization dan paket mobile belum ada |

**Build & jalan (Windows, toolchain GNU):**

```powershell
cargo +stable-x86_64-pc-windows-gnu test --workspace
cargo +stable-x86_64-pc-windows-gnu build --release --workspace
# salin WebView2Loader.dll (x64) ke folder yang sama dengan fulgens.exe, lalu:
.\target\release\fulgens.exe
```

Detail perubahan per rilis ada di [CHANGELOG.md](CHANGELOG.md).

## Kenapa Fulgens?

*Fulgens fulgens* = nama latin **red panda**. Filosofinya: kecil, lincah, dan punya cakar (Shields) &mdash;
bukan binatang terbesar di hutan, tapi yang paling efisien.

| Pilar | Isi |
| --- | --- |
| **Shields** | `adblock-rust` (Brave, Mozilla Public License 2.0) + EasyList/EasyPrivacy/uBO-compatible + filter list updater + blocking **network-level** (jalan di Windows/WebView2; WKWebView/WebKitGTK menyusul) + cosmetic filter di semua platform |
| **TurboDL** | Download engine Rust: HTTP Range multi-koneksi, resume, queue, speed limit, checksum, media sniffing; desain clean-room dari IDM/FDM/Motrix/Gopeed tanpa menyalin kode proprietary/copyleft |
| **Feather** | Shell ~10&ndash;15 MB (runtime webview ikut OS), sleeping tabs, memory saver, cold start &lt; 300 ms |
| **Magnetic UI** | Animasi fisika (spring), snapping, hover magnetik halus, command palette; GPU-composited; anti-AI-slop, aksesibel WCAG 2.2 AA |
| **Universal** | Windows x64/ARM64, macOS universal, Linux x64/ARM64, Android multi-ABI, iOS; UI multi-bahasa (Fluent i18n) |
| **Resmi** | Signing, notarization, MSIX/AAB/IPA, winget/Flathub/Play/App Store &mdash; **tanpa bypass keamanan** |

## Peta repo

| Dokumen | Isi |
| --- | --- |
| [docs/PLAN.md](docs/PLAN.md) | Master plan: tujuan, prinsip, keputusan engine, scope, risiko, KPI, open questions |
| [docs/FEATURES.md](docs/FEATURES.md) | Spesifikasi fitur target greenfield + matriks fitur + ide dari browser/download manager lain + anti-fitur |
| [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) | Arsitektur teknis: crate, Shields pipeline per OS, TurboDL, i18n, data layout, pengujian |
| [docs/UI_UX.md](docs/UI_UX.md) | Brand token, tipografi, layout, motion token, interaksi magnetik, anti-slop, aksesibilitas, shortkeys |
| [docs/ROADMAP.md](docs/ROADMAP.md) | Fase 0&ndash;6, acceptance criteria, estimasi, KPI, definition of done, backlog pasca-1.0 |
| [docs/SOURCES.md](docs/SOURCES.md) | Referensi eksternal & dependency: lisensi, versi, apa yang dipakai/dibuang, catatan kepatuhan |
| [docs/DISTRIBUTION.md](docs/DISTRIBUTION.md) | Build matrix universal, jalur signing resmi per OS, store, auto-update, SBOM, biaya |
| [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) | Atribusi dependency open source dan daftar filter runtime |

## Ringkasan keputusan engine

1. **Track A (dipilih untuk v0.x &rarr; v1.0): WebView shell + Rust core** &mdash; `tao` 0.38 + `wry` 0.58+
   (WebView2 / WKWebView / WebKitGTK / Android WebView) + `adblock` 0.14.0 sebagai engine Shields +
   crate Rust baru (`fulgens-core`, `fulgens-shields`, `fulgens-download`, `fulgens-platform`).
   Ukuran kecil, maintenance rendah, kompatibilitas situs mengikuti engine OS.
2. **Track B (opsional, "Compat Pack"): Chromium/CEF embed** &mdash; kalau butuh ekstensi Chrome, Widevine/DRM,
   dan request interception yang seragam. Berat (100&ndash;250 MB) dan beban patch besar; build terpisah, nanti.
3. **Track C (eksperimen): Servo 0.9** &mdash; engine Rust murni, belum siap paritas, API embed masih WIP.
   Bukan backend v1; hanya spike riset.

Detail lengkap + trade-off di [docs/PLAN.md](docs/PLAN.md) dan [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md).

## Brand sekilas

| Token | Hex | Pakai |
| --- | --- | --- |
| Obsidian | `#0B0D10` | Background utama (dark) |
| Graphite | `#14181F` | Surface / panel |
| Fur Orange | `#F26B2E` | Aksen utama (satu-satunya aksen besar) |
| Ember | `#C63D1A` | Hover / pressed / gradien fur |
| Cream | `#F6EDE3` | Teks utama dark / muka red panda |
| Maroon | `#3A1512` | Eye mask / elemen dekoratif brand |

Icon: [`assets/fulgens-512.png`](assets/fulgens-512.png), PNG 16&ndash;512, [`assets/fulgens.ico`](assets/fulgens.ico), [`assets/fulgens.svg`](assets/fulgens.svg) (wrapper gambar).

## Lisensi

MPL-2.0 &mdash; sama seperti Brave dan Servo. Lihat [LICENSE](LICENSE) dan [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
