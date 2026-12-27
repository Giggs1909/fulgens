# Fitur Fulgens — Spesifikasi Target Greenfield

Dokumen ini adalah spesifikasi fitur target Fulgens v1.0 yang dibangun **dari nol**. Setiap baris adalah
kebutuhan yang harus diimplementasikan di repo baru, plus dari browser/download manager mana idenya
diambil &mdash; **ide, bukan kode proprietary/copyleft**.

## 1. Spesifikasi target v1.0 per area

| Area | Target v1.0 (greenfield) | Catatan |
| --- | --- | --- |
| Desktop shell | `tao` 0.38 + `wry` 0.58+; chrome UI webview (HTML/CSS/JS bundled) + child webview per tab; IPC JSON | Ditulis dari nol di Fase 1 |
| Engine | Track A: WebView2 (Win), WKWebView (macOS/iOS), WebKitGTK (Linux), Android WebView (Kotlin) | Lihat ADR-001 di `PLAN.md` |
| Shields | `adblock` 0.14.0; network blocking + cosmetic + scriptlets + resource replacement di **5 OS**; per-site level Off/Relaxed/Standard/Strict; stats; list updater | Windows: `WebResourceRequested`; macOS/iOS: `WKContentRuleList`; Linux: WebKitGTK filter store; Android: `shouldInterceptRequest` + JNI |
| Download | TurboDL greenfield: HTTP Range multi-koneksi (8 default, maks 16), resume journal, queue, speed limit, SHA-256 opsional, `Zone.Identifier`, handoff cookie/referer/UA | Tanpa cap 200 entri; riwayat unduhan di SQLite |
| Tabs | Pinned, groups, vertical tab strip, drag reorder, sleeping tabs/memory saver, split view, session restore, closed-tab history (cap 25) | Workspaces "Lairs" |
| Navigasi | Omnibox + autocomplete (history/bookmarks), bangs, paste-and-go, command palette, tab search, shortcuts | Tanpa trending search dari server |
| Konten | Reader mode, find-in-page, zoom per-host, HTTPS-only, GPC, screenshot + print lintas OS (5 OS) | DevTools via WebView OS di desktop |
| Tema | Token Fulgens: Obsidian/Graphite/Fur Orange/Ember/Cream/Maroon; dark default, light, AMOLED, accent | `prefers-reduced-motion`; WCAG 2.2 AA |
| i18n | Fluent (`.txt`), mulai `en` + `id`, semua string chrome/halaman built-in | Siap RTL |
| Mobile | Android: Kotlin + Material 3, JNI ke Rust; iOS: SwiftUI + WKWebView + xcframework | Shields + TurboDL + tab sync lokal (backup) |
| Distribusi | Windows MSIX/Store + EXE Authenticode + winget; macOS Developer ID notarized + MAS opsional; Linux Flatpak/Snap/deb/rpm/AppImage/AUR; Android AAB (Play) + APK; iOS TestFlight/App Store | Semua lewat jalur resmi, tanpa bypass |
| Update | Signed auto-update Ed25519 + channel stable/beta; Sparkle 2 di macOS | Store/package manager di kanal masing-masing |
| Privasi | Tanpa telemetry default; crash report opt-in; clear-on-exit; cookie policy per site; private tabs | Config schema v1 segar, tanpa data lama |

## 2. Matriks fitur Fulgens

| # | Fitur | Prioritas | Effort | Fase | Sumber ide |
| --- | --- | --- | --- | --- | --- |
| 1 | Greenfield bootstrap: Cargo workspace (`fulgens`, `fulgens-core`, `fulgens-shields`, `fulgens-download`, `fulgens-platform`), CI skeleton, config schema v1 | P0 | M | 1 | Arsitektur sendiri |
| 2 | Shell desktop: `tao` 0.38 + chrome webview + child webview per tab + omnibox dasar + IPC JSON | P0 | L | 1 | wry/tao docs |
| 3 | `adblock` 0.14.0 di `fulgens-shields` + golden test suite | P0 | S | 2 | Brave |
| 4 | Network Shields Windows (`WebResourceRequested`), macOS (`WKContentRuleList`), Linux (WebKitGTK filter store) | P0 | L | 2 | WebView2/WebKit docs |
| 5 | Network Shields Android (`shouldInterceptRequest` + JNI) & iOS (`WKContentRuleList`) lewat `fulgens-shields` | P0 | L | 2/5 | Brave iOS/Android |
| 6 | Filter list updater otomatis + status di UI (ETag/Last-Modified, last updated, jumlah rule) | P0 | M | 2 | Brave / uBO |
| 7 | Per-site Shields panel: Off/Relaxed/Standard/Strict, breakdown ads/trackers/scripts/frames/cookies | P1 | M | 2 | Brave / Tor Browser |
| 8 | TurboDL engine: HTTP Range multi-koneksi (8 default, maks 16), dynamic split, queue | P0 | L | 3 | IDM/FDM/Motrix/Gopeed |
| 9 | Resume tahan crash (journal `.fulgens/dl/*.json`, validasi If-Range/ETag/Last-Modified, SHA-256 opsional) | P0 | M | 3 | IDM/aria2 |
| 10 | Speed limiter, pause/resume, retry exponential, fallback single-stream | P1 | M | 3 | IDM/FDM |
| 11 | Browser handoff: cookie/referer/UA webview &harr; download; menu konteks "Download with TurboDL" | P0 | M | 3 | IDM/FDM |
| 12 | Download UI: progress, speed/ETA, antrean, kategori, search, buka folder, paste URL | P0 | M | 3 | IDM/Motrix |
| 13 | Media sniffing (HLS `.m3u8`) & gabung segmen | P2 | L | pasca | Gopeed |
| 14 | Sleeping tabs / memory saver (unload webview setelah idle, placeholder saat dipilih) | P0 | M | 4 | Edge |
| 15 | Vertical tabs + tab groups + workspaces ("Lairs") | P0 | L | 4 | Edge / Vivaldi / Arc |
| 16 | Command palette + tab search (aksi, tab, history, workspace jump) | P1 | S | 4 | Vivaldi / Chrome |
| 17 | History/bookmarks SQLite tanpa cap + full-text search (FTS5) | P1 | M | 4 | Chrome/Firefox |
| 18 | Reader mode + kontrol tipografi | P2 | M | 4 | Firefox/Safari |
| 19 | HTTPS-only + GPC + cookie policy per site + clear-on-exit | P1 | M | 4 | Tor Browser / Brave |
| 20 | Tab containers/profiles | P2 | L | pasca | Firefox |
| 21 | Opsi Tor mode (Arti, opt-in per tab) | P2 | L | pasca | Tor Browser |
| 22 | Screenshot + print lintas OS (macOS/Linux/Android/iOS) | P1 | M | 4 | Firefox/Edge |
| 23 | i18n Fluent (en, id) untuk semua halaman built-in & menu | P0 | M | 1 | Firefox |
| 24 | Tema Fulgens (token, light/dark/AMOLED, accent) + `prefers-reduced-motion` | P0 | M | 1 | Sistem desain sendiri |
| 25 | Signed auto-updater (Ed25519) + channel stable/beta | P1 | L | 5 | Brave/Chrome |
| 26 | CI build universal + rilis bertanda tangan + SBOM | P1 | L | 5 | Arsitektur sendiri |
| 27 | Windows MSIX (Store) + winget; macOS notarized DMG; Flatpak/Flathub; AAB (Play); iOS TestFlight | P1 | L | 5 |  |
| 28 | Crash reporting & diagnostics opt-in | P2 | S | 6 | Firefox/Sentry |
| 29 | Import bookmark/history dari Chrome/Firefox/Edge/Brave (CSV/JSON; tanpa impor password plaintext) | P2 | M | pasca |  |
| 30 | Password manager (OS keychain) + autofill | P2 | L | pasca |  |
| 31 | Built-in WebGPU start background (opt-in, anti-slop) | P2 | S | 6 | Chrome |

## 3. Fitur dari browser lain

| Browser | Ditiru | Tidak ditiru |
| --- | --- | --- |
| **Brave** | Shields, `adblock-rust`, list updater, stats | BAT/token/crypto, ads rewarding |
| **Edge** | Vertical tabs, workspace, sleeping tabs, split screen, Collections | Sidebar copilot, MSN feed, shopping |
| **Chrome** | Omnibox UX, profiles, DevTools, Tab search, WebGPU | Google account sync default, Privacy Sandbox topik, telemetry |
| **Firefox** | Reader mode, containers, HTTPS-only, i18n Fluent, bookmark backup | Pocket, telemetry, Studies |
| **Tor Browser** | Security levels (Safer/Safest), HTTPS-only, privacy-first defaults, opsi rute Tor | Default Tor latency |
| **Vivaldi** | Command palette, tab stacks, notes panel, quick commands | Fungsionalitas yang terlalu padat |
| **Arc/Zen** | Sidebar focus, spaces, "quiet" chrome, keyboard-first | Gimmick animasi berlebih |
| **Safari** | Baca bersih, tab groups, kontinuitas | Ekosistem terkunci |

## 4. Playbook download manager (clean-room)

Yang dipelajari dari IDM, FDM, Motrix, Gopeed, aria2, lalu ditulis dari nol dalam Rust tanpa menyalin kode:

1. **Dynamic segmentation** (IDM): mulai 8 koneksi, kalau ada segmen lambat, potong segmen jadi dua dan
   alihkan ke koneksi baru (limit 16). Hanya jika server `Accept-Ranges: bytes`.
2. **Server probe**: `HEAD` atau `GET Range: bytes=0-0` untuk `Content-Length`, `ETag`, `Last-Modified`,
   `Content-Disposition`. Kalau server tidak range &rarr; single stream mode.
3. **Resume journal**: tulis state segmen + validator di `.fulgens/dl/<id>.json` secara atomik
   (temp + rename). Saat resume, kirim `If-Range`; kalau `200` bukan `206` &rarr; restart file.
4. **File preallocation** sparse + tulis paralel di tiap offset (`seek` + `write`), merge dilakukan di file yang sama.
5. **Integrasi browser**: handoff URL final, cookies (per site), `Referer`, `User-Agent` dari webview,
   intercept download event WebView2/WKWebView/WebKitGTK/Android; menu konteks "Download with TurboDL".
6. **Queue & scheduler**: prioritas, batas aktif (default 3), speed limit token-bucket global + per task.
7. **Keamanan file**: sanitasi nama (Windows reserved names, path traversal), tidak menimpa file secara
   default (` (1)` suffix), file sementara `.part`, hapus `.part` kalau dibatalkan.
8. **Checksum**: SHA-256 opsional dari URL/format `url.sha256`; verifikasi selesai.
9. **Media sniffing** (Gopeed/FDM): deteksi `.m3u8` / `.mpd`, gabung segmen dengan ffmpeg (eksternal
   opsional) &mdash; tahap 2.
10. **Multi-protocol** (Motrix/Gopeed/aria2): BitTorrent/ed2k/FTP/Metalink tidak masuk v1.0; bisa jadi
    tambahan opt-in terpisah. Jangan memakai kode GPL-3.0 (Gopeed) atau GPL-2.0 (aria2) ke repo MPL-2.0 ini.

Referensi lisensi: Motrix (MIT) boleh dikutip konsep/protokol MDXP; Gopeed/aria2 hanya dibaca untuk
memahami perilaku.

## 5. Anti-fitur (sengaja tidak dibuat)

- Token/crypto reward, dompet, NFT, "crypto mining on idle".
- Sidebar AI / chat bubble yang tidak diminta.
- Affiliate/shopping injector, kode referral di URL.
- VPN berbayar bawaan, upsell.
- News feed / sponsored content baru tab.
- Telemetry on-by-default atau "anonymous usage" tanpa opt-out jelas.
- Animasi dekoratif berlebih (pulsing glow, confetti, parallax di chrome).
- Bypass keamanan (SmartScreen, Gatekeeper, Play Protect, notarisasi, review).

## 6. Target keamanan & privasi

- Enkripsi config yang sensitif; OS keychain untuk token/kunci (mis. sync nanti).
- Sandbox runtime webview (memakai sandbox OS: AppContainer/WebView2, WKWebView, WebKitGTK bubblewrap di Flatpak).
- CSP ketat di halaman built-in (`chrome.html`, settings, history) dan tidak ada remote script.
- Auto-update dengan tanda tangan Ed25519; gagal verifikasi = tolak.
- Minimal permission Android/iOS; iOS App Privacy "Data Not Collected"; Play Data Safety sesuai.
- `fulgens-shields` tidak pernah mengirim URL/history ke server; list updater hanya mengunduh daftar statik.
- SBOM + `cargo audit`/`cargo deny` + Dependabot di CI.
