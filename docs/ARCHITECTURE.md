# Arsitektur Teknis — Fulgens

> Proyek greenfield: dibangun dari nol dalam Rust (edition 2024, MPL-2.0). Dokumen ini menjelaskan
> target arsitektur Fulgens v1.0. Semua nama crate/path di bawah adalah rencana; implementasi mengikuti
> fase di `ROADMAP.md`.

## 1. Diagram besar

```
┌──────────────────────────────────────────────────────────────────────┐
│                        Fulgens Desktop App (Rust)                    │
│  tao 0.38 window ── chrome WebView (HTML/CSS/JS token UI, i18n)      │
│        │                                                             │
│        ├─ Tab WebViews (wry 0.58+): WebView2 / WKWebView / WebKitGTK │
│        │      ▲ network intercept hooks per platform                 │
│        │      └─ download events ──► TurboDL                         │
│        │                                                             │
│  fulgens-core (state, config, tabs, history, i18n, theme)           │
│  fulgens-shields (adblock 0.14, lists, policy, stats, converter)    │
│  fulgens-download (tokio + reqwest, segments, journal, queue)       │
│  fulgens-platform (win/mac/linux hooks, updater, keychain)          │
└───────────────┬───────────────────────────────┬──────────────────────┘
                │ C ABI / JNI / Swift           │ shared static lib
       ┌────────┴────────┐              ┌───────┴────────┐
       │ Android (Kotlin)│              │ iOS (SwiftUI)  │
       │ WebView + JNI   │              │ WKWebView +    │
       │ shouldIntercept │              │ WKContentRule  │
       └─────────────────┘              └────────────────┘
```

## 2. Struktur repo (target)

```
fulgens/
├─ Cargo.toml                 # workspace + package desktop "fulgens"
├─ crates/
│  ├─ fulgens-core/           # config, session, tabs model, history, bookmarks, i18n, theme
│  ├─ fulgens-shields/        # adblock engine, list manager, per-platform converters, FFI
│  ├─ fulgens-download/       # TurboDL engine
│  └─ fulgens-platform/       # win/mac/linux specifics (optional)
├─ src/
│  ├─ main.rs                 # window + webviews + IPC
│  ├─ chrome/                 # chrome UI assets (dibundel include_str! / assets)
│  ├─ pages/                  # start, history, bookmarks, settings, downloads, shields
│  └─ bin/setup.rs            # installer helper (feature "installer")
├─ assets/                    # icon fulgens.{ico,icns,png,svg}
├─ android/                   # Kotlin app + JNI wrapper
├─ ios/                       # SwiftUI app + WKContentRuleList + xcframework
├─ docs/                      # dokumen ini
└─ .github/workflows/         # CI matrix, release, signing, SBOM
```

Repo dimulai dari nol: root package `fulgens` dibuat dengan `cargo new`, lalu crate workspace
`fulgens-core`, `fulgens-shields`, `fulgens-download`, dan `fulgens-platform` ditambahkan sebagai member.
Tidak ada rename package, impor config, atau data dari codebase lain. Identitas runtime ditetapkan sejak
awal: single-instance mutex `Local\FulgensSingleInstance`, UA token `Fulgens/<versi>`, icon
`fulgens.ico`, dan path config `%APPDATA%\Fulgens\config.json` (Win) /
`~/Library/Application Support/Fulgens/` (macOS) / `~/.config/fulgens/` (Linux).

Config schema v2 adalah kontrak baru: versioned (`schema_version: 2`, migrasi v1 di memori), divalidasi ketat saat load,
default lengkap ditulis saat first-run, dan tidak punya jalur impor data aplikasi/browser lain.

## 3. Crate & dependency plan

| Crate | Isi | Dependency utama |
| --- | --- | --- |
| `fulgens` (bin) | Window, chrome webview, tab webviews, IPC, hooks, pages | `tao 0.38`, `wry 0.58+`, `serde`, `serde_json`, `url`, `base64`, `fulgens-core`, `fulgens-shields`, `fulgens-download`; Win: `webview2-com`, `windows` |
| `fulgens-core` | Config schema v2 (fresh, versioned) + validasi, tab/session model, history/bookmark store (SQLite via `rusqlite` bundled), i18n (`fluent` 0.16 + `fluent-bundle`), theme tokens, C ABI (`ffi.rs`) untuk mobile | `serde`, `serde_json`, `url`, `rusqlite`, `fluent`, `unic-langid` |
| `fulgens-shields` | `adblock = 0.14`, list manager, updater HTTP, policy per-site, stats, converter WKContentRuleList/WebKitGTK, FFI/JNI | `adblock 0.14`, `reqwest` (rustls), `serde`, `serde_json`, `url` |
| `fulgens-download` | Probe, segment planner, Range worker pool, journal atomik, queue, speed limiter, checksum | `tokio`, `reqwest` (rustls, stream), `sha2`, `serde`, `serde_json`, `sanitize-filename` |
| `fulgens-platform` (opsional) | Path config, updater (Ed25519), keychain, zone id, power/memory info | `directories`, `ed25519-dalek`, `keyring` |

### Catatan `adblock` 0.14.0

- Dipakai sejak hari pertama di versi 0.14.0; tidak ada versi lama yang dibawa.
- Default features: `embedded-domain-resolver`, `full-regex-handling`, `single-thread`.
  `single-thread` membuat `Engine` **!Send + !Sync**; kalau engine perlu diakses dari beberapa thread
  (mis. worker blocking + UI), pakai `default-features = false` lalu aktifkan hanya yang diperlukan
  (`embedded-domain-resolver`, `full-regex-handling`, `css-validation`), atau bungkus `Engine` per-thread.
- API inti:

```rust
use adblock::{Engine, FilterSet, ParseOptions, Request};

let mut fs = FilterSet::new(false /* debug_info */);
fs.add_filter_list(easylist, ParseOptions::default());
let engine = Engine::new_with_filter_set(fs);
let req = Request::new(url, source_url, "image", "").unwrap();
let res = engine.check_network_request(&req); // blocked? replaced? redirected?
```

- Fitur cek: network blocking, cosmetic (`cosmetic_resources` / `hidden_class_id_selectors`),
  scriptlets (`resources.json`), `content-blocking` feature untuk generate JSON WKContentRuleList.
- Setiap perubahan versi dependency `adblock` wajib lewat golden test Shields (`fulgens-shields`)
  karena API/feature bisa berubah antar rilis.

## 4. Shields pipeline per platform

| Platform | Network interception | Cosmetic/scriptlet | Catatan |
| --- | --- | --- | --- |
| Windows | WebView2 `WebResourceRequested` (`add_WebResourceRequestedFilter("*")`) lewat `webview2-com` | `AddScriptToExecuteOnDocumentCreated` + CSS | Hook native per tab webview |
| macOS | `WKContentRuleList` (JSON block/ignore/cosmetic rules) via `WKUserContentController.addContentRuleList` | Rule `css-display-none` + user script | `content-blocking` feature `adblock` menghasilkan JSON; batas ukuran rule dapat dipecah per kategori |
| Linux | WebKitGTK `UserContentFilterStore` / `WebKitUserContentFilter` (JSON) + user script | `WebKitUserStyleSheet` / script | Cek versi WebKitGTK minimum; fallback cosmetic-only bila network filter tidak tersedia |
| Android | `WebViewClient.shouldInterceptRequest` &rarr; JNI `fulgens_shields_check(url, page, type)` | `WebView.evaluateJavascript` (cosmetic) | Return `WebResourceResponse("text/plain","utf-8", EMPTY)` untuk block |
| iOS | `WKContentRuleList` (shared converter) | Rule + `WKUserScript` | Converter sama dengan macOS; limit rule, dipecah |

**List manager**: list default (`easylist`, `easyprivacy`, `brave-unbreak?`, uBO filters atau set setara)
diunduh saat runtime (tidak dibundel ke installer untuk alasan lisensi), disimpan per-list + metadata
(`etag`, `last_modified`, `updated_at`, `count`), pakai `If-None-Match`/`If-Modified-Since`. Build ulang
engine di background; swap engine secara atomik (ArcSwap atau mutex).

**Per-site policy**: `shields[host] = { enabled, block_scripts, block_frames, block_cookies?, cosmetic, level }`.
Levels: Off / Relaxed / Standard / Strict (ala Brave & Tor Browser). **Stats**: counter blocked per
tab/site/total.

## 5. TurboDL (fulgens-download)

### 5.1 State machine

```
Queued ──► Probing ──► Downloading(segments N) ──► Merging/Verifying ──► Completed
  │            │              │  ▲                      │
  │            ▼              ▼  │                      ▼
  └──────► Failed ◄──── Paused ──┘                 Failed (checksum)
```

### 5.2 Model

```rust
struct DownloadTask {
  id: String, url: String, final_url: String, file_name: String, dir: PathBuf,
  total: Option<u64>, etag: Option<String>, last_modified: Option<String>,
  ranges: Vec<Segment>,          // { start, end, downloaded, temp_offset }
  status: Status, priority: u8, max_conns: u8,
  headers: HeaderMap,            // Cookie, Referer, UA dari webview
  checksum: Option<Hash>,        // sha256
}
```

### 5.3 Alur

1. **Probe**: `HEAD` (fallback `GET Range: bytes=0-0`). Simpan `Content-Length`, `Accept-Ranges`,
   `ETag`, `Last-Modified`, `Content-Disposition` (nama file).
2. **Plan**: rencanakan `min(8, max_conns)` segmen merata; buka file `.part` (sparse/set_len total).
3. **Workers**: tiap worker `GET` dengan `Range: bytes=a-b`, `If-Range: <etag|last-modified>`,
   tulis via `tokio::fs::File::seek` + `write_all`, update counter atomik.
   Dynamic split: kalau worker lebih lambat dari median > 20% selama > 5 s dan segmen > 4 MB &rarr; belah.
4. **Journal**: flush state ke `.fulgens/dl/<id>.json` tiap 1 s/1 MB (temp + rename). Saat start app,
   load journal & resume. Jika `If-Range` membalas 200 &rarr; restart seluruh task.
5. **Selesai**: semua `ranges[i].downloaded == len` &rarr; verifikasi ukuran & (opsional) SHA-256 &rarr;
   rename `.part` &rarr; nama final (hindari tabrakan nama), tulis `Zone.Identifier` di Windows (Mark-of-the-Web).
6. **Speed limit**: token bucket global + per task; update UI 4&times;/s (bukan tiap chunk).
7. **Fallback**: tanpa `Accept-Ranges` &rarr; 1 koneksi stream biasa; error 416/429/503 &rarr; backoff.

### 5.4 Integrasi browser

- Desktop: intercept event download dari webview (WebView2 `DownloadStarting` / wry download handler;
  WKWebView `decidePolicyForNavigationAction` / `WKNavigationDelegate`; WebKitGTK `download-started`).
  Ambil cookies via platform API, `Referer` halaman aktif, UA yang dimodifikasi (`Fulgens/<ver>`),
  lalu serahkan `DownloadTask` ke TurboDL (jangan pakai aliran download default webview).
- Android: `DownloadListener` &rarr; JNI `start_download(url, ua, cookies, referer)`; TurboDL di Rust
  dengan foreground service; simpan di `Downloads/Fulgens/`.
- iOS: `WKNavigationDelegate` `decidePolicyFor .download` &rarr; shared Rust engine (background URLSession
  untuk kooperativitas OS) atau native fallback.

### 5.5 Fase lanjutan
- HLS: unduh `.m3u8`, gabung segmen, remux dengan ffmpeg opsional.
- BitTorrent: tidak di v1.0; jika perlu, crate `librqbit` (terpisah) agar tidak membebani binary.

## 6. WebView & chrome UI

- Pola chrome: **satu window tao**, chrome UI WebView (HTML/CSS/JS) + konteks WebView per tab.
- Semua halaman built-in dibundel (`include_str!`), tanpa CDN eksternal; CSP `default-src 'self'`.
- IPC JSON (eval `window.__fulgens(...)` / custom protocol). Pesan: tab lifecycle, navigasi, downloads,
  shields, config, theme, i18n.
- High-DPI & GPU: biarkan kompositing di-engine OS; animasi UI memakai CSS transform/opacity;
  `prefers-reduced-motion` dimap ke pengaturan app.
- WebGPU: hanya opsional di halaman baru (background animasi singkat, opt-in), bukan syarat.
- Custom URL scheme: `about:` pages (`fulgens://start`), `fulgens://downloads`, `fulgens://settings`.

## 7. Sleeping tabs & memory saver

- Timer per tab: setelah idle (default 30 mnt, bisa diatur 5 mnt&ndash;6 jam / off) dan bukan tab aktif
  di window mana pun, hancurkan child webview tapi simpan metadata (url, title, favicon, scroll pos
  opsional, form state tidak dijamin).
- Saat diaktifkan kembali, buat webview baru lalu navigate; tampilkan skeleton halus tanpa kedip.
- Tab audio/video (media playing) dan tab dengan unsaved form (`beforeunload`? tidak reliable) dikecualikan.
- Mode "Memory saver" menampilkan badge di tab tidur; statistik hemat RAM di halaman settings.

## 8. Penyimpanan data

| Data | Lokasi default |
| --- | --- |
| Config | `%APPDATA%\Fulgens\config.json` (Win) / `~/Library/Application Support/Fulgens/` (mac) / `~/.config/fulgens/` (Linux) |
| History, bookmarks | `fulgens-data.db` (SQLite) di folder data yang sama, WAL mode; tanpa cap |
| Filter lists | `<data>/shields/lists/<id>.txt` + `meta.json` |
| Downloads journal | `<data>/downloads/dl/<id>.json` |
| Cache / webview data | folder webview OS (WebView2 user data folder, WKWebsiteDataStore, WebKitGTK data dir) |
| Portable mode (opsional) | `fulgens-data\` di sebelah exe bila `--portable` |

## 9. i18n

- Format: **Fluent** (`.txt`) di `locales/en/main.txt`, `locales/id/main.txt`, dst.
- Semua string di chrome UI, halaman built-in, menu, dan dialog diambil dari `t(key, args)`.
- Deteksi locale OS; fallback `en`. RTL disiapkan (`dir=rtl` untuk `ar`, `he`).
- Tanggal/angka via `Intl` di UI; tidak ada hardcode string di Rust kecuali nama produk.

## 10. Updater & signing

- Manifest JSON per channel: `{ version, notes_url, assets: [{ platform, arch, url, size, sha256 }], published_at }`,
  ditandatangani **Ed25519** (public key di-embed di binary). Signature diverifikasi sebelum download dijalankan.
- Windows: MSIX/Store update atau custom installer untuk EXE; macOS: Sparkle 2 (EdDSA) di DMG;
  Linux: paket repo/Flatpak/Snap mengurus update; Android/iOS: store/TestFlight & Play.
- Rollback: simpan versi sebelumnya untuk DMG/EXE setup; channel stable/beta terpisah.

## 11. Pengujian

- Unit: validasi config schema v2 (fresh + versioned + migrasi v1→v2), sanitasi nama file, segment planner, range merge,
  journal parsing, policy Shields per-site.
- Golden test Shields: potongan URL + daftar filter kecil, assert block/allow/cosmetic.
- Integrasi download: server lokal (Range, ETag, throttle, 429, server tanpa range), test resume setelah kill.
- UI: Playwright untuk halaman built-in (chrome, settings, downloads) di mode dev.
- CI matrix: `fmt`, `clippy -D warnings`, `cargo test`, `cargo audit`, `cargo deny`, build 6 lane desktop + Android.
- Benchmark: startup time, binary size, idle RSS (criterion + script release).
- Aksesibilitas: axe-core untuk halaman built-in di CI (target 0 violation serius).

## 12. Performa (budget)

- Cold start < 300 ms (5 tab restore; tanpa network).
- Shell binary < 15 MB (release, strip, lto, codegen-units=1, opt-level "s").
- Idle 1 tab < 120 MB; 10 tab dengan sleeping setelah 30 mnt < 300 MB.
- Update UI saat download di-throttle 250 ms untuk menghindari boros CPU.

## 13. Batasan yang diketahui

- `wry` tidak menyediakan network interception lintas platform &rarr; hook native per OS
  (Windows/Linux/macOS/iOS/Android) dibangun di `fulgens-shields` sejak Fase 2.
- WKContentRuleList punya batas jumlah rule; converter harus memecah daftar dan tidak semua sintaks adblock bisa dipetakan
  (fallback: cosmetic via CSS user style, network filter beda).
- WebView2 adalah engine Edge (Chromium); `navigator.userAgentData` masih melaporkan Edge dan renderer `msedgewebview2.exe`
  &mdash; UA string dibersihkan dengan token `Fulgens/<ver>`. Tidak bisa menghapus jejak API ini 100% tanpa engine sendiri (Track B/C).
