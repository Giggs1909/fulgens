<div align="center">
  <img src="assets/fulgens-512.png" alt="Fulgens" width="132" height="132">
  <h1>Fulgens</h1>
  <p><strong>Browser Rust yang ringan, cepat, dan punya cakar.</strong><br>
  Shields di semua OS &middot; TurboDL &middot; UI magnetik yang tenang &middot; 5 OS.</p>
</div>

> **Status: PLAN (pre-code, greenfield).** Fulgens dirancang dan dibangun **dari nol** sebagai proyek
> Rust baru; repo ini adalah benihnya: master plan, arsitektur, spesifikasi fitur, riset sumber, dan
> aset brand. Tidak ada basis kode lama yang dilanjutkan, di-fork, atau diimpor &mdash; seluruh kode
> ditulis dari awal di repo baru `Giggs1909/fulgens`.

## Kenapa Fulgens?

*Fulgens fulgens* = nama latin **red panda**. Filosofinya: kecil, lincah, dan punya cakar (Shields) &mdash;
bukan binatang terbesar di hutan, tapi yang paling efisien.

| Pilar | Isi |
| --- | --- |
| **Shields** | `adblock-rust` (Brave, Mozilla Public License 2.0) + EasyList/EasyPrivacy/uBO-compatible + filter list updater + blocking **network-level di semua platform** |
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
