<div align="center">
  <img src="assets/fulgens-512.png" alt="Fulgens" width="132" height="132">
  <h1>Fulgens</h1>
  <p><strong>Browser Rust yang ringan, cepat, dan punya cakar.</strong><br>
  Shields dengan engine adblock Rust milik Brave &middot; TurboDL &middot; Mods web gaya Morphe/Xposed (rewritten) &middot; UI magnetik yang tenang &middot; target 5 OS (desktop dulu).</p>
  <p><sub>Versi working tree: <code>0.1.0</code> &middot; belum ada rilis GitHub yang diterbitkan &middot; bangun dari source</sub></p>
</div>

> **Status: `v0.1.0` (working tree, 2026-12-27; belum ada rilis GitHub).** Fulgens dibangun **dari nol** sebagai proyek Rust baru di repo
> `Giggs1909/fulgens` &mdash; tidak ada basis kode lama yang di-fork atau diimpor. Lini versi dipatok ke `0.1.0` sampai user mengonfirmasi perubahan versi. Shell desktop, Shields
> runtime dengan source **Brave `adblock-rust`** yang di-vendor, refresh otomatis + custom filters, zapper elemen,
> script YouTube, subsistem **Mods** gaya Morphe/Xposed yang ditulis ulang untuk WebView, TurboDL, panel chrome,
> HTTPS-only, reader mode, vertical tabs, split view, dan pipeline build/paket desktop sudah ada di repo.
> Native Xposed/LSPosed **tidak** bisa dijalankan di desktop WebView2; lihat batasan di bawah.

## Status v0.1.0

| Area | Kondisi |
| --- | --- |
| **Shell desktop** (`tao` + `wry`) | Jalan: 1 window (lebar minimum 480 px), chrome WebView + 1 child WebView per tab, restore sesi (`session.json`), omnibox (URL / pencarian DuckDuckGo + saran dari history/bookmarks), tab baru/tutup/pindah, reopen closed tab, back/forward/reload, find-in-page, tema Dark/Light/AMOLED, aksen kustom, density, skala UI 90–150%, gaya tab, ikon monokrom, dan kurangi gerakan (semua tersimpan di config v2) |
| **Chrome UI** | Toolbar + 4 panel: **Shields** (badge jumlah blocked di tombol, statistik, level Off/Relaxed/Standard/Strict, tombol **Refresh lists** dengan status `Refreshing lists…`, tombol **Zap element** + hint), **Downloads** (koneksi paralel 1/2/4/8/16, paste URL, speed/ETA/connections live, copy URL), **Library** (bookmarks + history), **Settings** (tema, **Customize**: density, skala UI 90–150%, gaya tab, warna aksen, ikon monokrom, kurangi gerakan; zoom, print, DevTools, sleep/close tab, hapus data, HTTPS-only, vertical tabs, split view, limit kecepatan, kartu **Mods** dengan switch per-mod). Reader mode button, command palette 23 aksi, saran omnibox, find bar. Responsif sampai 480 px |
| **Shields runtime** (`fulgens-shields`) | Engine: crate `adblock` 0.14.0 milik Brave di-vendor di `vendor/adblock-rust/` (upstream commit `c69c8156e8eaa3bdf66545127e3c1915fe7dd7a9`, MPL-2.0), di-exclude dari workspace dan ditautkan lewat path. Daftar default enabled: **EasyList + EasyPrivacy + uBlock Origin filters**; AdGuard Base opsional. Refresh HTTP di background saat startup jika daftar basi/hilang (`needs_refresh`, ambang `DEFAULT_REFRESH_AGE_SECS` = 86.400 dtk), timer periodik 6 jam, kegagalan fetch dilog per-list, daftar lokal tanpa URL dilewati. **Custom filters**: list `custom` (`lists/list-custom.txt`, "Custom filters") + `append_custom_rule` (validasi satu baris, maks. 1.024 byte, dedupe, rebuild). Policy per-situs Off/Relaxed/Standard/Strict (`shields/policy.json`). **Intersep jaringan (Windows/WebView2)**: request guard `WebResourceRequested` dipasang **sebelum navigasi pertama** (build tanpa `.with_url` -> pasang guard -> `load_url`), request diblokir dijawab `403`, `fulgens://` dilewati, counter blocked + panel refresh live (throttle ~250 ms). **Cosmetic + scriptlet**: initialization script sebelum script halaman + re-inject saat `PageLoadEvent::Finished`, `ShieldsRefreshed`, perubahan Mod, dan zapper. **Zapper**: `src/zapper.js` overlay picker, klik kirim IPC `fulgens-zap:<selector>`, Esc batal; selector divalidasi (maks. 300 karakter, tanpa CR/LF/NUL) lalu ditambah sebagai `<host>##<selector>` ke custom list. **YouTube**: `src/youtube_adblock.js` di host YouTube saja &mdash; strip field iklan dari `ytInitialPlayerResponse`/`ytInitialData`, response fetch/XHR `/youtubei/v1/player|next`, sembunyikan selector iklan, mute/seek/klik skip. **Belum**: intersep jaringan di WKWebView/WebKitGTK (baru Windows); `$redirect`/`$removeparam` belum diterapkan |
| **Mods (rewritten Morphe/Xposed-style)** | `src/mods.rs`: runtime toggle per-mod tersimpan di `<data>/mods.json` (default semua aktif), script dihitung per-URL, atribut `data-fulgens-*` di `<html>` dipakai CSS/JS sehingga toggle off menonaktifkan efek saat re-inject. Bawaan: **`spotify-web`** (sembunyikan/mute/skip iklan + upsell di `open.spotify.com`), **`instaeclipse-web`** (sembunyikan post/story sponsored &amp; suggested, longgarkan copy/context menu di `instagram.com`), **`nexalloy-web`** (unlock copy/select/context menu untuk semua situs web). Command IPC `{"cmd":"set_mod_enabled","id":"...","enabled":bool}`; kartu Mods di Settings. **Ini tweak web yang ditulis ulang, bukan modul Xposed/LSPosed native** &mdash; desktop WebView2 tidak punya runtime hook native Android, dan shell Android/iOS belum ada |
| **TurboDL** (`fulgens-download`) | `DownloadEngine` multi-koneksi (HTTP Range, default 8, clamp `1..=16`) + resume + retry + journal di `<data>/downloads/dl`, target `<data>/downloads` atau `downloads.directory` (relatif di-anchor ke data dir, absolut dipakai apa adanya); panel Downloads: tambah URL http(s) dengan koneksi paralel per-download (`connections` opsional, fallback config), Paste URL, pause/resume/cancel, remove (UI-only), buka folder, Copy URL, ticker 600 ms; live speed/ETA/connections. Limit kecepatan global di Settings (`speed_limit_kbps`, clamp `0..=1_048_576`, simpan saat blur/Enter) diterapkan ke engine saat startup |
| **HTTPS-only** | Config `privacy.https_only` (default `true`) ditegakkan di `apply_https_only` untuk navigasi (`navigate` dan `create_tab`); hanya `http://` yang di-upgrade ke `https://`. Switch di Settings + snapshot `https_only`. **Caveat**: klik link in-page (TabNav) belum ditulis ulang |
| **Reader mode** | `{ "cmd": "reader_mode" }` menyuntik overlay `#__fulgens_reader` + `<style id="__fulgens_reader_style">` yang bisa di-toggle; clone `article`/`main`/`body`, buang elemen non-konten dan atribut berbahaya; kolom baca 680 px; `Esc` menutup. **Caveat**: `<style>` inline bisa diblokir CSP ketat (`style-src`) |
| **Vertical tabs** | Config `tabs.vertical_tabs` (default `false`); chrome WebView jadi sidebar kiri full-height 240 px (maks. 50% lebar window), content pindah ke kanan lewat `layout_rects`/`relayout`. Switch di Settings + aksi palette |
| **Split view** | Config `tabs.split_view` (default `false`); tab aktif di kiri, tab berikutnya (wrap) di kanan dengan gap 1 px lewat `split_content_rects`/`split_pair`; fallback satu pane jika tab &lt; 2. Switch di Settings + aksi palette |
| **i18n** | Fluent **152 key** (`locales/en/main.txt` + `locales/id/main.txt`), locale `en` + `id`, di-serve lewat `fulgens://localhost/i18n.json` dan snapshot chrome. Termasuk key UI Shields/zapper/Mods: `shields-zap`, `shields-zap-hint`, `shields-refreshing`, `mods-title`, `mods-hint`, `mods-empty`, plus key Appearance: `settings-density`, `settings-accent`, `settings-ui-scale`, `settings-monochrome-icons`, `settings-reduce-motion` |
| **Distribusi** | CI (`.github/workflows/ci.yml`, matrix Ubuntu/Windows/macOS: fmt, clippy `-D warnings`, test, build release) + release workflow (tag `v*`: ZIP Windows flat + `WebView2Loader.dll`, DMG macOS universal, tar.gz + `.deb` Linux, **raw executable** Windows exe + `WebView2Loader.dll` + Linux ELF + macOS Mach-O universal dengan sidecar `.sha256` yang di-stage otomatis, SBOM CycloneDX best-effort, `SHA256SUMS`, GitHub Release rilis normal `prerelease=false`). Tes lokal: `fulgens` 44, `fulgens-core` 22, `fulgens-download` 32 + 2 doctest, `fulgens-shields` 23 + 1 doctest; `fmt --check`, `clippy -D warnings`, `node --check` (app.js, zapper.js, youtube_adblock.js) bersih. **Belum ada GitHub Release `v0.1.0`**: tag `v0.1.0` akan memicu release workflow yang membangun ZIP Windows, DMG macOS, tar.gz + `.deb` Linux, 4 raw executable, sidecar `.sha256`, SBOM, dan `SHA256SUMS`; ukuran dan SHA-256 akan digenerate saat rilis tersebut dibuat |

**Belum ada (menuju target docs v1.0):**

- Shell/paket native **Android &amp; iOS**, dan runtime **Xposed/LSPosed native** &mdash; belum ada folder `android/` atau `ios/`, release workflow belum punya job mobile. Mods yang ada hanya tweak web yang disuntikkan ke halaman.
- Engine browser masih WebView2 (Windows) / WKWebView / WebKitGTK, belum diganti ke engine native/CEF; GPU acceleration mengandalkan kompositor webview.
- Tab groups, workspaces, screenshot.
- History SQLite FTS (masih `library.json`, dibatasi 200 entri).
- Signed auto-update (Ed25519), code signing/notarization publik, MSIX, Flatpak, AppImage, rilis winget resmi (manifest winget di repo dipatok ke `0.1.0` dengan `InstallerSha256` placeholder, belum diajukan ke winget-pkgs).
- Intersep jaringan tetap Windows/WebView2 saja; build macOS/Linux belum memblokir request jaringan. `$redirect`/`$removeparam` belum ada; remove download masih UI-only.
- Selector/cosmetic yang disuntikkan setelah load bisa melewatkan elemen dinamis paling awal (initialization script membantu untuk dokumen awal). Mod web bergantung pada struktur DOM situs target yang bisa berubah kapan saja.
- HTTPS-only belum menulis ulang klik link in-page (TabNav); reader mode memakai `<style>` inline yang bisa diblokir CSP ketat.
- Vertical tabs dan split view tercakup unit test geometrinya, tetapi render CSS sidebar/pane belum diverifikasi visual di WebView sungguhan. UI baru Shields/zapper/Mods juga baru diverifikasi statis + unit test.
- Artefak macOS/Linux dirancang dibangun oleh release workflow di CI dan belum pernah dijalankan langsung di mesin macOS/Linux (belum ada rilis terbit); host pengembangan ini Windows.

**Build & jalan (Windows, toolchain GNU):**

```powershell
cargo +stable-x86_64-pc-windows-gnu fmt --all -- --check
cargo +stable-x86_64-pc-windows-gnu clippy --workspace --all-targets -- -D warnings
cargo +stable-x86_64-pc-windows-gnu test --workspace
cargo +stable-x86_64-pc-windows-gnu build --release --workspace
# salin WebView2Loader.dll (x64) ke folder yang sama dengan fulgens.exe, lalu:
.\target\release\fulgens.exe
```

**Build & install lokal (Windows, per-user):** belum ada ZIP rilis untuk diunduh. Bangun binary release dari source (perintah di atas), lalu stage ZIP flat + `.sha256` secara lokal:

```powershell
python packaging\windows\package.py --version 0.1.0
```

Script ini menulis `dist\fulgens-0.1.0-windows-x64.zip`, `dist\fulgens-0.1.0-windows-x64.zip.sha256`, dan folder staging `dist\fulgens-0.1.0-windows-x64\` berisi 6 file flat: `fulgens.exe`, `WebView2Loader.dll`, `README.md`, `LICENSE`, `THIRD_PARTY_NOTICES.md`, `CHANGELOG.md`. Salin `packaging\windows\install.ps1` dan `uninstall.ps1` ke folder hasil ekstrak/staging (skrip installer tidak ikut di ZIP), lalu jalankan dari folder itu:

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File .\install.ps1
# atau jalankan langsung dari repo: powershell -NoProfile -ExecutionPolicy Bypass -File packaging\windows\install.ps1 -SourceDir <folder hasil ekstrak>
```

Install per-user menyalin file ke `%LOCALAPPDATA%\Programs\Fulgens`, membuat shortcut Start Menu (opsional Desktop), dan menambah entri uninstall HKCU; uninstall lewat Settings &gt; Apps atau `uninstall.ps1` (`-RemoveData` untuk menghapus `%APPDATA%\Fulgens`). Jalur **Inno Setup** (`packaging/windows/fulgens.iss`) dan **winget** (`packaging/windows/winget/`) disiapkan untuk rilis resmi yang sudah ditandatangani; manifest winget dipatok ke `0.1.0` dengan `InstallerSha256` placeholder (64 nol) yang harus di-refresh dari `fulgens-0.1.0-windows-x64.zip.sha256` setelah rilis `v0.1.0` dibuat, dan belum disubmit ke winget-pkgs. Build CI macOS (`.dmg` universal) dan Linux (`.tar.gz` + `.deb`) memakai skrip di `packaging/`; belum ada signing/store distribution: build dev tidak ditandatangani, dan rilis publik tetap butuh signing resmi (SmartScreen/Gatekeeper/Play Protect tidak di-bypass).

**Rilis `v0.1.0` (belum diterbitkan):** saat tag `v0.1.0` dibuat, Release workflow akan membangun dan mengunggah ZIP Windows x64, DMG macOS universal, `.tar.gz` + `.deb` Linux x64, SBOM CycloneDX best-effort, `SHA256SUMS`, serta 4 raw executable + 8 sidecar `.sha256` (total 18 aset). Ukuran dan hash belum ada di repo ini dan akan digenerate saat rilis.

**Raw executable (rencana untuk rilis `v0.1.0`):**

| Berkas yang akan diterbitkan | Platform |
| --- | --- |
| `fulgens-0.1.0-windows-x64.exe` | Windows x64 (PE x64) |
| `fulgens-0.1.0-windows-x64-WebView2Loader.dll` | Windows x64 (DLL pendamping wajib di folder yang sama dengan exe) |
| `fulgens-0.1.0-linux-x64` | Linux x64 (ELF 64-bit x86-64) |
| `fulgens-0.1.0-macos-universal` | macOS universal (Mach-O fat) |

- **Windows x64 (raw):** taruh exe dan `WebView2Loader.dll` di folder yang sama, lalu jalankan exe-nya; butuh WebView2 Runtime. Exe ini adalah `fulgens.exe` yang sama dengan yang ada di dalam ZIP.
- **Linux x64 (raw):** `chmod +x fulgens-0.1.0-linux-x64` lalu jalankan; butuh GTK 3 + WebKitGTK 4.1 (`libgtk-3-0`, `libwebkit2gtk-4.1-0`). Binary ELF-nya sama dengan yang ada di `tar.gz`; `tar.gz`/`.deb` tetap jalur lengkap untuk bundle + integrasi desktop.
- **macOS universal (raw):** `chmod +x fulgens-0.1.0-macos-universal` lalu jalankan; binary Mach-O fat universal yang diekstrak dari `Fulgens.app` (ad-hoc signed karena CI tidak punya signing identity; belum notarized). Gatekeeper bisa memblokir karena karantina &mdash; pakai DMG untuk install normal atau izinkan eksplisit; DMG tetap jalur install normal.
- Unduhan raw ELF/Mach-O bisa kehilangan bit executable setelah diunduh, jadi `chmod +x` wajib di Linux/macOS. Tiap raw file punya sidecar `.sha256` sendiri; `SHA256SUMS` mencakup 9 berkas utama (tanpa sidecar dan tanpa `SHA256SUMS`).

Detail versi dan perubahan ada di [CHANGELOG.md](CHANGELOG.md). Tidak ada tautan unduhan atau hash rilis yang diklaim sampai `v0.1.0` benar-benar diterbitkan.

## Kenapa Fulgens?

*Fulgens fulgens* = nama latin **red panda**. Filosofinya: kecil, lincah, dan punya cakar (Shields) &mdash;
bukan binatang terbesar di hutan, tapi yang paling efisien.

| Pilar | Isi |
| --- | --- |
| **Shields** | Source **Brave `adblock-rust`** (`adblock` 0.14.0, MPL-2.0) di-vendor di `vendor/adblock-rust/` + EasyList/EasyPrivacy/uBlock Origin filters default + refresh otomatis + custom list/rule + zapper elemen + script YouTube + cosmetic/scriptlet; intersep jaringan jalan di Windows/WebView2 (WKWebView/WebKitGTK menyusul) |
| **Mods** | Tweak web gaya Morphe/Xposed yang ditulis ulang (`spotify-web`, `instaeclipse-web`, `nexalloy-web`), toggle persisten di `mods.json`, disuntik lewat initialization script + re-inject; bukan hook native Xposed/LSPosed |
| **TurboDL** | Download engine Rust: HTTP Range multi-koneksi (pilih 1/2/4/8/16 per download), resume, queue, limit kecepatan global, checksum, media sniffing; desain clean-room tanpa menyalin kode proprietary/copyleft |
| **Feather** | Shell ringan (runtime webview ikut OS), sleeping tabs, memory saver; target cold start &lt; 300 ms |
| **Magnetic UI** | Animasi fisika (spring), snapping, hover magnetik halus, command palette (23 aksi + tab + bookmark/history), vertical tabs, split view, saran omnibox, find-in-page, chrome responsif sampai 480 px; GPU-composited; aksesibel WCAG 2.2 AA |
| **Universal** | Target Windows x64/ARM64, macOS universal, Linux x64/ARM64, Android multi-ABI, iOS; UI multi-bahasa (Fluent i18n, 152 key en/id). Pipeline CI + rilis desktop 3 OS (Ubuntu/Windows/macOS) sudah ada; baru Windows yang terverifikasi lokal, mobile belum ada |
| **Resmi** | Target: signing, notarization, MSIX/AAB/IPA, winget/Flathub/Play/App Store &mdash; **tanpa bypass keamanan**. Di `v0.1.0` ini belum ada rilis publik, signing/notarization, maupun auto-update; build dev tidak ditandatangani dan jalur packaging disiapkan untuk rilis resmi |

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
| [vendor/adblock-rust/](vendor/adblock-rust/) | Source Brave `adblock-rust` yang di-vendor + [FULGENS-VENDOR.md](vendor/adblock-rust/FULGENS-VENDOR.md) (provenance, lisensi, cara update) |
| [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) | Atribusi dependency open source dan daftar filter runtime |
| [.github/workflows/](.github/workflows/) | CI desktop 3 OS (`ci.yml`) dan pipeline rilis tag `v*` (`release.yml`) |
| [packaging/](packaging/) | Skrip dan manifest paket desktop: Windows (zip, install per-user, Inno Setup, MSIX, winget), macOS (`Info.plist`, `.app`, DMG), Linux (`.desktop`, tar.gz, `.deb`, template Flatpak); lihat [packaging/README.md](packaging/README.md) |
| [scripts/](scripts/) | Utilitas build, termasuk `make-icns.py` untuk `assets/fulgens.icns` |

## Ringkasan keputusan engine

1. **Track A (dipilih untuk v0.x &rarr; v1.0): WebView shell + Rust core** &mdash; `tao` 0.38 + `wry` 0.58+
   (WebView2 / WKWebView / WebKitGTK / Android WebView) + `adblock` 0.14.0 (source Brave `adblock-rust` yang di-vendor) sebagai engine Shields +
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

Icon: [`assets/fulgens-512.png`](assets/fulgens-512.png), PNG 16&ndash;512, [`assets/fulgens.ico`](assets/fulgens.ico), [`assets/fulgens.icns`](assets/fulgens.icns) (dibuat `scripts/make-icns.py`), [`assets/fulgens.svg`](assets/fulgens.svg) (wrapper gambar).

## Lisensi

MPL-2.0 &mdash; sama seperti Brave dan Servo. Lihat [LICENSE](LICENSE) dan [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
