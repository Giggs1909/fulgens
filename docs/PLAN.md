# Master Plan — Fulgens

> Status: PLAN (pre-code) · Proyek greenfield: dibangun dari nol · Lisensi: MPL-2.0

## 1. Ringkasan eksekutif

Fulgens adalah browser **Rust-first** untuk Windows, macOS, Linux, Android, dan iOS yang dirancang dan
ditulis **dari nol** (greenfield). Idenya mengambil pola terbaik dari browser dan download manager yang
sudah ada, lalu menyatukannya dalam satu produk yang ringan, cepat, privat, dan enak dipakai:

- **Brave** &rarr; konsep Shields (engine `adblock-rust`), filternya sendiri, tidak ada bloat.
- **Microsoft Edge** &rarr; vertical tabs, sleeping tabs, workspaces, split view.
- **Firefox** &rarr; reader mode, container/profile terpisah, HTTPS-only, Fluent i18n.
- **Tor Browser** &rarr; mode privasi bertingkat + opsi rute Tor (Arti, Rust) untuk tab tertentu.
- **Chrome/Chromium** &rarr; omnibox cepat, profil, DevTools, dukungan WebGPU.
- **Vivaldi / Arc / Zen** &rarr; command palette, spaces/workspaces, sidebar focus.
- **IDM / FDM / Motrix / Gopeed / aria2** &rarr; download manager multi-koneksi, resume, queue, media sniffing.

Fulgens adalah **proyek baru dari nol**: tidak ada basis kode lama yang dilanjutkan, di-fork, atau
diimpor. Seluruh kode aplikasi (root binary `fulgens`, crate `fulgens-core`, `fulgens-shields`,
`fulgens-download`, `fulgens-platform`, aplikasi Android Kotlin, aplikasi iOS SwiftUI) ditulis dari awal
di repo baru `Giggs1909/fulgens`, dengan config schema baru dan pipeline rilis baru. Referensi dari
proyek lain hanya dipakai sebagai **dependency open source berlisensi kompatibel** atau **inspirasi
fitur/UX** &mdash; bukan salinan kode.

Yang **tidak** dilakukan: menyalin kode proprietary (Chrome, Edge, IDM, FDM, dsb. bukan open source),
menyalin kode GPL/AGPL ke repo MPL-2.0 ini, membajak source Firefox atau Chromium lalu mengklaim
sebagai karya sendiri, membundel filter list berlisensi GPL ke installer, atau membypass code
signing/store review.

## 2. Prinsip produk

1. **Maximal yang berguna, bukan maximal yang lebay.** Fitur masuk hanya kalau sering dipakai, tidak
   menambah > 2 MB idle RAM per fitur, dan tidak melanggar privasi.
2. **Cepat dulu, animasi belakangan.** Tidak ada animasi yang memblokir input atau membuat tab terasa lambat.
3. **Satu produk inti, banyak modular backend.** Webview shell dulu; engine lain (Chromium/CEF, Servo)
   bisa ditukar di belakang abstraksi `BrowserBackend` tanpa membongkar UI.
4. **Privasi default.** Tanpa telemetry wajib, tanpa iklan afiliasi, tanpa akun wajib.
5. **Resmi dan legal.** Installer ditandatangani, paket masuk store resmi, lisensi bersih, SBOM tersedia.
6. **Tenang dan jelas.** Anti AI-slop: tidak ada gradient ungu, emoji, glass di mana-mana, atau badge meaningless.
7. **Greenfield, bukan tempelan.** Setiap crate, config schema, dan pipeline rilis dirancang untuk
   Fulgens sejak commit pertama; tidak ada jalur kompatibilitas data aplikasi lain di v1.0.

## 3. Keputusan engine — ADR-001

| Track | Backend | Berat | Situs/DRM | Ekstensi | Rust? | Platform | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- |
| **A** | System WebView (WebView2 / WKWebView / WebKitGTK / Android WebView) + Rust core | Kecil (shell ~10&ndash;15 MB) | Bagus mengikuti engine OS; Widevine tergantung OS/runtime | Tidak ada (kecuali built-in/market internal) | Core Rust, UI web | 5 OS | **Dipilih untuk v0.x &rarr; v1.0** |
| **B** | Chromium/CEF embed (mis. CEF atau `tauri-runtime-cef`) | Berat (100&ndash;250 MB) | Paling lengkap, DRM & ekstensi Chrome | Ya | C++ dominan | Desktop | Opsional: "**Fulgens Compat Pack**" kalau Track A tidak cukup; build terpisah, nanti |
| **C** | Servo 0.9 (`servo` crate, embed API WIP) | Sedang | Belum paritas; Discord/GitHub bisa rusak | Tidak | Ya | Desktop/Android | **Spike riset saja**, bukan v1 |

Catatan riset (26 Des 2026):

- **Chromium** (BSD-3-Clause) matang, tapi C++ dan DRM Widevine proprietary; mempatch/mendistribusikan
  Chromium full butuh tim sendiri. Layak hanya sebagai backend opsional.
- **Servo** MPL-2.0, `servo` 0.9.0 di crates.io (11 Des 2026), sudah WebGL+WebGPU, Windows/macOS/Linux/Android,
  tapi API embedding masih WIP.
- **Ladybird** 2026.52.0 masih alpha, transisi besar ke Rust, belum ada Android/iOS.
- **Verso** (browser di atas Servo) sudah archived/tidak dimaintain.

Kenapa bukan langsung Chromium (seperti Brave)? Karena tujuan kita **ringan, Rust-first, dan bisa
dirawat solo/small team**. Track A memanfaatkan engine yang sudah di-update OS dan ditulis sebagai shell
Rust tipis di atas `tao` + `wry`. Kalau kebutuhan DRM/ekstensi nanti dominan, Track B ditambahkan sebagai
build terpisah, bukan mengganti Track A.

## 4. Ruang lingkup

### 4.1 Must-have v1.0

**Core browser**
- Tabs: pinned, groups, vertical tab strip, drag reorder, sleeping tabs/memory saver, split view.
- Windows/workspaces (nama "Lairs" &mdash; sarang), session restore, closed-tab history (cap 25).
- Omnibox: URL/search, autocomplete dari history/bookmarks, bangs (`!g`, `!ddg`, `!yt`, ...), paste-and-go.
- Command palette (`Ctrl+K`), cepat dan keyboard-first.
- Bookmarks, history (SQLite, tanpa cap), downloads, find-in-page, reader mode, zoom per-host.

**Shields (semua OS)**
- Network blocking + cosmetic filtering + scriptlets + resource replacement via `adblock` 0.14.0.
- Per-site policy (Off/Relaxed/Standard/Strict; breakdown ads/trackers/scripts/frames/cookies), global
  toggle, stats (blocked/saved), filter list updater (ETag/Last-Modified).
- Default lists: EasyList, EasyPrivacy, + list uBO-compatible/Brave (cek lisensi per file); diunduh saat
  runtime, tidak dibundel ke installer; sumber diumumkan transparan.

**TurboDL**
- Multi-koneksi (8 default, maks 16), resume tahan crash, queue, speed limit, checksum SHA-256 opsional,
  safe filename, `Zone.Identifier` di Windows, integrasi cookie/referer/UA dari webview.
- Media sniffing HLS (`.m3u8`) sebagai tahap 2; BitTorrent tidak masuk v1.0 (opsi eksternal/plugin).

**UI/UX**
- Light + dark + AMOLED, aksen custom; token design konsisten; `prefers-reduced-motion`.
- i18n mulai `en` + `id` (Fluent), siap tambah bahasa lain.
- Aksesibilitas WCAG 2.2 AA; navigasi keyboard penuh; zoom 200% tanpa kehilangan fitur.

**Keamanan & privasi**
- HTTPS-only, GPC/DNT, block third-party cookies (opsional per situs), clear-on-exit pilihan.
- Tanpa telemetry default. Crash report opt-in.
- Config schema v2 yang baru, versioned, dan tervalidasi sejak awal (migrasi v1 di memori); instalasi bersih selalu mulai dari
  config kosong tanpa membaca data aplikasi atau browser lain.

**Distribusi resmi**
- Windows: EXE/MSIX (Store), winget; macOS: DMG/notarized, MAS opsional; Linux: deb/rpm/AppImage/Flatpak/Snap;
  Android: APK + AAB (Play), iOS: TestFlight/IPA (App Store, WebKit).
- Auto-update bertanda tangan (Ed25519) per platform; SBOM CycloneDX; rilis ditandatangani.

### 4.2 Nice-to-have (pasca-1.0 / opt-in)
- Tab containers/profiles, Tor mode per-tab via Arti, sync E2EE (opsional), HLS/BT manager lanjutan,
  ekstensi ringan internal, Track B Compat Pack, importer bookmark/history dari Chrome/Firefox/Edge/Brave
  (CSV/JSON; impor password plaintext tidak didukung), password manager via OS keychain.

### 4.3 Non-goals
- Meniru 100% fitur Chrome/Edge enterprise.
- Bypass code signing, store review, atau SmartScreen.
- Menyalin penuh source code Firefox/Chromium ke dalam repo ini.
- Crypto wallet, reward token, AI sidebar, VPN berbayar, news feed, affiliate shopping.
- Menjadikan codebase browser lain sebagai basis, fork, atau kelanjutan Fulgens.

## 5. Risiko & mitigasi

| Risiko | Dampak | Mitigasi |
| --- | --- | --- |
| Kompatibilitas situs dengan WebView OS (mis. Linux WebKitGTK lemah di Google Meet/Netflix) | Tinggi di Linux/macOS | Uji jurus situs populer per OS; sediakan Track B Compat Pack untuk kasus DRM/ekstensi; pesan jelas di halaman update |
| `adblock-rust` `single-thread` feature bikin Engine `!Send+!Sync` | Arsitektur multi-thread | Cek feature flags; kalau butuh multithread, pakai `default-features = false` + feature lain, atau Engine per-thread/Arc<Mutex> |
| Hook network interception harus ditulis native per OS (WebView2, WKWebView, WebKitGTK, Android WebView) | Fitur inti | Pipeline Shields per platform dibangun di Fase 2 dengan golden test per OS (lihat ARCHITECTURE §4) |
| Signing Windows mahal (OV/EV/Azure Artifact Signing) | Biaya & trust | MSIX lewat Store gratis; Azure Artifact Signing ~$9.99/bln jika memenuhi syarat; sementara rilis "beta" dengan peringatan yang jujur |
| Aturan iOS (App Store 2.5.6 wajib WebKit) | Tidak bisa bawa engine sendiri di iOS | iOS pakai WKWebView + WKContentRuleList; opsi entitlement EU hanya riset jangka panjang |
| Play target API 36+ (31 Agu 2026) | Blokir update | CI patch target SDK, uji di Fase 5 |
| Multi-koneksi download dibenci server/rate limit | Gagal/koneksi ditolak | Hormati `Retry-After`, fallback single-stream, batasi default 8, tidak agresif |
| Memory leak webview banyak tab | Perf buruk | Sleeping tabs, limit renderer, profiling otomatis di CI (benchmark), batas proses |
| Lisensi filter list (EasyList dll.) | Legal | Tidak bundle list berlisensi GPL ke installer; download saat runtime dari sumber resmi + atribusi |
| Waktu pengembangan solo (greenfield: semua komponen ditulis dari nol) | Mundur | Scope MVP ketat; tiap fase rilis, bukan big-bang; pakai dependency matang (`tao`, `wry`, `adblock`, `tokio`, `reqwest`) |

## 6. KPI & target

| Area | Metrik | Target v1.0 |
| --- | --- | --- |
| Startup | Cold start s/d halaman mulai tampil | < 300 ms (SSD, 5 tab restore) |
| Binary | Ukuran installer Windows x64 | < 15 MB (tanpa webview runtime) |
| Memori | Idle 1 tab / 10 tab | < 120 MB / < 600 MB (sleeping tabs aktif) |
| TurboDL | Throughput single server 8 koneksi vs 1 | &ge; 1.6x lebih cepat (file besar, tanpa cap server) |
| TurboDL | Resume setelah kill | 100% (byte tidak korup, SHA-256 cocok) |
| Shields | Block rate di uji referensi EasyList | &ge; 90% recall pada test suite internal |
| Stabilitas | Crash-free sessions | &ge; 99.5% |
| Aksesibilitas | axe/WCAG 2.2 AA | 0 violation serius di semua halaman built-in |
| Baterai/motion | Rata-rata FPS animasi chrome | 60 fps di hardware 5 tahun, `prefers-reduced-motion` dimatikan |

## 7. Open questions

1. **Budget signing**: siap bayar Apple Developer ($99/thn) dan Azure Artifact Signing (~$9.99/bln) atau OV cert ($150&ndash;300/thn)?
2. **Nama repo & brand**: `Giggs1909/fulgens` public, default branch `main`, lisensi MPL-2.0.
3. **Track B timing**: kapan "Compat Pack" (CEF/Chromium) dijadwalkan? Rekomendasi: setelah v1.0 Track A stabil.
4. **Mobile strategy**: Android/iOS dibangun setelah desktop v0.5, atau paralel? Rekomendasi: desktop dulu, mobile di Fase 5.
5. **Urutan rilis publik pertama**: GitHub Releases (beta bertanda tangan) dulu, atau langsung submit ke store setelah `0.9.0-rc`?
6. **Filter lists bawaan**: bundel saat first-run dari internet atau sertakan salinan? Rekomendasi: unduh saat runtime.

## 8. Langkah berikut sesudah plan ini

1. Seed repo baru `Giggs1909/fulgens` dengan dokumen ini, brand assets, dan `LICENSE` (MPL-2.0).
2. Bootstrap Cargo workspace dari nol: root package `fulgens` + crate `fulgens-core`,
   `fulgens-shields`, `fulgens-download`, `fulgens-platform`.
3. Bangun shell desktop: window `tao` 0.38, chrome WebView (HTML/CSS/JS bundled, CSP `default-src 'self'`),
   child WebView per tab, IPC JSON, omnibox dasar.
4. Implementasi `fulgens-shields` (`adblock` 0.14.0) + network layer di kelima OS.
5. Implementasi `fulgens-download` (HTTP Range, resume, queue) + UI downloads.
6. UI dengan token di `docs/UI_UX.md` (vertical tabs, command palette, sleeping tabs) + i18n Fluent `en` + `id`.
7. Siapkan rilis bertanda tangan + auto-updater.
8. Publikasikan build pertama di GitHub Releases.
