# Roadmap — Fulgens

> Asumsi tim: 1 developer full-time + kontributor lepas, AI-assisted. ETA untuk tim 3&ndash;4 orang
> sekitar 40&ndash;50% lebih cepat. Semua tanggal target relatif terhadap mulai Fase 1. Proyek dimulai
> dari nol (greenfield): Fase 1 adalah bootstrap workspace Rust pertama. Versi saat
> ini dipatok ke `0.1.0` sampai user mengonfirmasi perubahan versi; label rilis di
> fase berikutnya di bawah adalah target rencana, bukan versi yang sudah terbit.

## Ringkasan fase

| Fase | Durasi | Tema | Rilis |
| --- | --- | --- | --- |
| **0** | 2&ndash;3 hari | Seed dokumen, riset referensi, brand asset, repo baru | &mdash; |
| **1** | Minggu 1&ndash;3 | Greenfield bootstrap: Cargo workspace dari nol, shell + tab + omnibox, design tokens, i18n, config baru | `0.1.0` |
| **2** | Minggu 3&ndash;6 | Shields di semua OS + filter updater | `0.4.0-alpha` |
| **3** | Minggu 6&ndash;9 | TurboDL engine + Downloads UI | `0.5.0-beta` |
| **4** | Minggu 9&ndash;12 | Sleeping tabs, vertical tabs, workspaces, command palette, perf | `0.6.0-beta` |
| **5** | Minggu 12&ndash;16 | Mobile parity, signing, store, auto-update, CI rilis | `0.9.0-rc` |
| **6** | Minggu 16&ndash;19 | Hardening, aksesibilitas, audit, dokumentasi | **`1.0.0`** |
| Pasca | &mdash; | HLS, Tor (Arti), containers, Track B Compat Pack, sync, import | `1.x` |

## Fase 0 &mdash; Seed (selesai dengan dokumen ini)

- [x] Riset referensi: `adblock-rust`, engine browser (WebView OS, Servo, Ladybird, Chromium), download
  manager, UI stack Rust, kebijakan distribusi.
- [x] Tulis PLAN, FEATURES, ARCHITECTURE, UI_UX, ROADMAP, SOURCES, DISTRIBUTION, THIRD_PARTY_NOTICES.
- [x] Brand asset: icon SVG + PNG + ICO.
- [x] Seed repo baru `Giggs1909/fulgens` dengan dokumen + brand (belum ada kode aplikasi).
- Exit criteria: repo public baru ada, dokumen lengkap, icon valid, lisensi MPL-2.0, zero kode lama terbawa.

## Fase 1 &mdash; Greenfield bootstrap & Fondasi (Minggu 1&ndash;3) → `0.1.0`

Deliverable:
- Cargo workspace dari nol: root package `fulgens` + member `fulgens-core`, `fulgens-shields`
  (skeleton API), `fulgens-download` (skeleton), `fulgens-platform` (opsional: path + single-instance
  `Local\FulgensSingleInstance`).
- Shell desktop: window `tao` 0.38 + chrome WebView (HTML/CSS/JS bundled, CSP `default-src 'self'`) +
  child WebView per tab (`wry` 0.58+) + IPC JSON + omnibox dasar (URL/search, enter, paste-and-go) +
  navigasi back/forward/reload.
- Config schema v2 baru: `schema_version: 2` (migrasi v1 di memori), versioned, divalidasi ketat, default lengkap ditulis saat
  first-run ke `%APPDATA%\Fulgens\config.json` (Win) dkk.; tidak ada impor data aplikasi/browser lain.
- Chrome UI mulai memakai design token (warna, spacing, tipografi) + light/dark/AMOLED.
- i18n Fluent: `en` + `id` untuk chrome, settings, start, history, bookmarks, downloads.
- Motion dasar: tab open/close, press feedback, reduced-motion.
- Skeleton lint/test/CI: `cargo fmt --check`, `cargo clippy -D warnings`, unit test, matrix build awal
  (Windows/macOS/Linux; lane Android/iOS disiapkan).

Acceptance:
- [ ] Clone bersih &rarr; `cargo build` sukses tanpa langkah manual (kecuali dependency OS yang
      terdokumentasi); `cargo fmt --check`, `clippy -D warnings`, dan `cargo test` hijau.
- [ ] Build Windows x64 menghasilkan `fulgens.exe`; icon benar di taskbar/explorer.
- [ ] Fresh install membuat config baru + database kosong secara otomatis; tidak membaca atau
      mengimpor data aplikasi/browser lain.
- [ ] Semua teks UI di chrome & pages ada di `.txt`; ganti locale ke `id` membuat 100% UI berbahasa Indonesia.
- [ ] Smoke test baseline lolos: buka window, buka/tutup tab, navigasi URL, omnibox search,
      back/forward/reload, restore sesi 5 tab.
- [ ] Cold start < 400 ms di mesin referensi.

## Fase 2 &mdash; Shields everywhere (Minggu 3&ndash;6) → `0.4.0-alpha`

Deliverable:
- Integrasikan `adblock` 0.14.0 + golden test suite.
- `fulgens-shields` crate dengan API stabil (list load, check, cosmetic, policy, stats).
- Network blocking di kelima OS: Windows (`WebResourceRequested`), macOS (`WKContentRuleList`),
  Linux (`WebKitGTK` filter store), Android (`shouldInterceptRequest` + JNI), iOS (`WKContentRuleList`).
- Filter list updater (ETag/Last-Modified, retry, status UI) + default list set (diunduh runtime).
- Shields popover baru (level Off/Relaxed/Standard/Strict, breakdown per kategori, stats).

Acceptance:
- [ ] Test referensi (100 URL uji) menunjukkan block rate setara Windows di macOS/Linux/Android/iOS
      (atau didokumentasikan selisihnya karena batasan engine).
- [ ] Update list berjalan di background tanpa freeze UI dan aman saat offline.
- [ ] Per-site toggle atau level berlaku persist setelah restart.
- [ ] Test golden filter lolos di CI untuk Windows + macOS + Linux.

## Fase 3 &mdash; TurboDL (Minggu 6&ndash;9) → `0.5.0-beta`

Deliverable:
- `fulgens-download`: probe, segment planner (8, maks 16), worker pool, dynamic split, journal atomik,
  resume pasca-kill, speed limit, checksum SHA-256, fallback single-stream.
- Handoff dari webview (cookies/referer/UA) di desktop; download page/panel baru.
- Queue UI: aktif/antre/selesai, pause/resume/cancel, buka folder, copy URL.
- `Zone.Identifier` di Windows; konflik nama file ditangani.

Acceptance:
- [ ] Download file 1 GB dari server uji: 8 koneksi &ge; 1.6&times; throughput single-stream (LAN lokal).
- [ ] Kill proses di tengah download &rarr; restart &rarr; resume menyelesaikan file dengan SHA-256 sama.
- [ ] Server tanpa `Accept-Ranges` &rarr; selesai via single stream; 429/503 &rarr; retry backoff.
- [ ] Nama file berbahaya (`CON`, `../evil`, karakter Windows invalid) disanitasi; tidak menimpa file existing.
- [ ] Memory tidak naik > 30 MB untuk file 1 GB (streaming ke disk).

## Fase 4 &mdash; Organisasi tab & performa (Minggu 9&ndash;12) → `0.6.0-beta`

Deliverable:
- Sleeping tabs/memory saver (default 30 menit, configurable, kecualikan media/active).
- Vertical tab strip (collapsible) + tab groups + workspaces ("Lairs").
- Command palette + tab search.
- History/bookmarks di SQLite tanpa cap + full-text search (FTS5).
- Screenshot & print lintas OS; reader mode polish; zoom per-host + page zoom global.

Acceptance:
- [ ] 10 tab idle: RSS total turun &ge; 40% setelah tab tidur (dibanding tanpa sleeping).
- [ ] Reaktivasi tab tidur memulihkan URL yang benar; tidak ada kehilangan data permanen.
- [ ] Tab reorder dengan 50 tab tetap 60 fps (perangkat referensi).
- [ ] Workspace switch < 100 ms untuk 20 tab restore.
- [ ] Screenshot/print berfungsi di Windows, macOS, Linux (dan mobile untuk screenshot).

## Fase 5 &mdash; Mobile parity & distribusi resmi (Minggu 12&ndash;16) → `0.9.0-rc`

Deliverable:
- Android: UI Material 3, Shields via JNI, TurboDL + download notification, tab sync lokal (backup).
- iOS: UI HIG, WKContentRuleList, share/export ringan, TestFlight build.
- Windows: MSIX (Microsoft Store) + winget manifest + installer EXE ditandatangani.
- macOS: DMG/PKG Developer ID + notarization + staple; optional MAS.
- Linux: deb/rpm/AppImage/Flatpak (Flathub submission), Snap.
- Android: AAB (Play), target API 36+, Play App Signing; iOS: App Store submission (WebKit).
- Signed auto-update (Ed25519) untuk desktop; alpha/beta channel.

Acceptance:
- [ ] Installer lolos SignTool verify / `codesign --verify` / `spctl` / `notarytool log` bersih.
- [ ] `winget install Fulgens` (atau ID winget) berhasil di mesin bersih.
- [ ] Flatpak build lolos `flatpak-builder-lint`; berjalan di sandbox.
- [ ] AAB lolos Play Console pre-launch report; target API 36.
- [ ] Update beta &rarr; stable ditandatangani dan terverifikasi; manifest rusak ditolak.
- [ ] SBOM CycloneDX dihasilkan di setiap rilis.

## Fase 6 &mdash; Hardening & 1.0 (Minggu 16&ndash;19) → `1.0.0`

Deliverable:
- Audit keamanan internal: CSP halaman built-in, IPC validasi, path traversal di installer/download,
  updater signature bypass test, dependency audit (`cargo audit`, `cargo deny`).
- Aksesibilitas: axe-core CI 0 violations, uji keyboard manual, screen reader spot check (NVDA/VoiceOver).
- i18n tambahan (mis. es, ja, zh) jika kontributor tersedia; minimal en + id sempurna.
- Dokumentasi pengguna (README, docs/user/), kebijakan privasi, kontribusi, CODE_OF_CONDUCT.
- Crash reporting opt-in + halaman About/diagnostik.
- Performance pass terakhir dan bug bash.

Acceptance (Definition of Done 1.0):
- [ ] Semua acceptance fase 1&ndash;5 lolos.
- [ ] Tidak ada bug blocker/critical terbuka; crash-free beta &ge; 99.5%.
- [ ] Security review internal selesai; tidak ada temuan high open.
- [ ] WCAG 2.2 AA audit lolos untuk halaman built-in.
- [ ] Rilis 1.0 tersedia di GitHub Releases (Win/macOS/Linux/Android; iOS TestFlight/App Store).
- [ ] Website/halaman rilis dengan SHA-256 + SBOM + changelog.

## Estimasi & realitas

| Skenario | Estimasi ke 1.0 |
| --- | --- |
| Solo developer full-time + AI | ~5&ndash;6 bulan |
| 2 developer | ~3&ndash;4 bulan |
| 3&ndash;4 developer | ~2&ndash;3 bulan |

Bottleneck realistis: review App Store (iOS), Play Console (Android) beberapa hari, verifikasi signing
Windows, dan debugging perbedaan engine WebKit/WebView2. Jangan jadwalkan rilis publik persis di hari review.

## Backlog pasca-1.0

| Item | Nilai | Catatan |
| --- | --- | --- |
| HLS / DASH download (gabung segmen) | Tinggi (video) | Butuh ffmpeg opsional |
| Tor mode per tab via Arti | Sedang | Ukuran + latensi; opt-in |
| Container tabs / profil | Sedang | Pemisahan cookies/storage |
| Track B "Compat Pack" (Chromium/CEF) | Tinggi untuk DRM/ekstensi | Build terpisah, effort besar |
| Sync E2EE | Sedang | Butuh backend atau WebDAV/file |
| Import bookmarks/history/cookie dari Chrome/Firefox/Edge/Brave | Tinggi | Format ekspor (CSV/JSON); tidak impor password tanpa enkripsi OS |
| Ekstensi internal (reader custom, dark mode per site) | Sedang | Hindari model ekstensi penuh dulu |
| WebGPU new-tab background opt-in | Rendah | Jangan ganggu reduced-motion/low-power |
| Sleep/energy saver mode | Sedang | Untuk laptop |
| Windows 11 Widgets / start menu integration | Rendah | Opsional |
| RSS / reading list | Rendah | Hati-hati bloat |

## KPI yang dilacak per rilis

- Cold start p50/p95, warm start, waktu buka 10 tab.
- Binary size & delta per rilis.
- Idle RSS 1 tab / 10 tab (dengan & tanpa sleeping).
- Throughput TurboDL 1 vs 8 koneksi pada server referensi.
- Shield block rate pada test suite referensi dan false positive rate (halaman populer).
- Crash-free sessions (opt-in telemetry builds) dan laporan bug per 1000 user.
- Lighthouse/axe untuk halaman start/settings (a11y + perf).
