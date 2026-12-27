<div align="center">
  <img src="assets/fulgens-512.png" alt="Fulgens" width="132" height="132">
  <h1>Fulgens</h1>
  <p><strong>Browser Rust yang ringan, cepat, dan punya cakar.</strong><br>
  Shields dengan engine adblock Rust milik Brave &middot; TurboDL &middot; Mods gaya Morphe/Xposed (rewritten) &middot; UI magnetik yang tenang &middot; target 5 OS (desktop dulu).</p>
  <p><a href="https://github.com/Giggs1909/fulgens/releases/latest"><strong>Download Fulgens (rilis terbaru)</strong></a> &middot;
  <a href="https://github.com/Giggs1909/fulgens/releases/tag/v0.3.0-alpha.7">Semua aset rilis v0.3.0-alpha.7</a></p>
  <p><sub>Rilis terbaru: <code>v0.3.0-alpha.7</code> (rilis normal, 18 aset: 9 berkas utama termasuk 4 raw executable + 8 <code>.sha256</code> + <code>SHA256SUMS</code>; release id <code>499375798</code>; CI main <code>52087099445</code>, CI tag <code>52087105454</code>, Release <code>52087105467</code> sukses). Verifikasi ukuran/SHA-256 dari aset <code>.sha256</code>/<code>SHA256SUMS</code> di halaman rilis.</sub></p>
</div>

> **Status: alpha (`v0.3.0-alpha.7`, 2026-12-27).** Fulgens dibangun **dari nol** sebagai proyek Rust baru di repo
> `Giggs1909/fulgens` &mdash; tidak ada basis kode lama yang di-fork atau diimpor. Shell desktop, Shields
> runtime dengan source **Brave `adblock-rust`** yang di-vendor, refresh otomatis + custom filters, zapper elemen,
> script YouTube, subsistem **Mods** gaya Morphe/Xposed yang ditulis ulang untuk WebView, TurboDL, panel chrome,
> HTTPS-only, reader mode, vertical tabs, split view, dan pipeline build/paket desktop sudah ada di repo.
> Native Xposed/LSPosed **tidak** bisa dijalankan di desktop WebView2; lihat batasan di bawah.

## Status v0.3.0-alpha.7

| Area | Kondisi |
| --- | --- |
| **Shell desktop** (`tao` + `wry`) | Jalan: 1 window (lebar minimum 480 px), chrome WebView + 1 child WebView per tab, restore sesi (`session.json`), omnibox (URL / pencarian DuckDuckGo + saran dari history/bookmarks), tab baru/tutup/pindah, reopen closed tab, back/forward/reload, find-in-page, tema Dark/Light/AMOLED tersimpan di config |
| **Chrome UI** | Toolbar + 4 panel: **Shields** (badge jumlah blocked di tombol, statistik, level Off/Relaxed/Standard/Strict, tombol **Refresh lists** dengan status `Refreshing lists…`, tombol **Zap element** + hint), **Downloads** (koneksi paralel 1/2/4/8/16, paste URL, speed/ETA/connections live, copy URL), **Library** (bookmarks + history), **Settings** (tema, zoom, print, DevTools, sleep/close tab, hapus data, HTTPS-only, vertical tabs, split view, limit kecepatan, kartu **Mods** dengan switch per-mod). Reader mode button, command palette 23 aksi, saran omnibox, find bar. Responsif sampai 480 px |
| **Shields runtime** (`fulgens-shields`) | Engine: crate `adblock` 0.14.0 milik Brave di-vendor di `vendor/adblock-rust/` (upstream commit `c69c8156e8eaa3bdf66545127e3c1915fe7dd7a9`, MPL-2.0), di-exclude dari workspace dan ditautkan lewat path. Daftar default enabled: **EasyList + EasyPrivacy + uBlock Origin filters**; AdGuard Base opsional. Refresh HTTP di background saat startup jika daftar basi/hilang (`needs_refresh`, ambang `DEFAULT_REFRESH_AGE_SECS` = 86.400 dtk), timer periodik 6 jam, kegagalan fetch dilog per-list, daftar lokal tanpa URL dilewati. **Custom filters**: list `custom` (`lists/list-custom.txt`, "Custom filters") + `append_custom_rule` (validasi satu baris, maks. 1.024 byte, dedupe, rebuild). Policy per-situs Off/Relaxed/Standard/Strict (`shields/policy.json`). **Intersep jaringan (Windows/WebView2)**: request guard `WebResourceRequested` dipasang **sebelum navigasi pertama** (build tanpa `.with_url` -> pasang guard -> `load_url`), request diblokir dijawab `403`, `fulgens://` dilewati, counter blocked + panel refresh live (throttle ~250 ms). **Cosmetic + scriptlet**: initialization script sebelum script halaman + re-inject saat `PageLoadEvent::Finished`, `ShieldsRefreshed`, perubahan Mod, dan zapper. **Zapper**: `src/zapper.js` overlay picker, klik kirim IPC `fulgens-zap:<selector>`, Esc batal; selector divalidasi (maks. 300 karakter, tanpa CR/LF/NUL) lalu ditambah sebagai `<host>##<selector>` ke custom list. **YouTube**: `src/youtube_adblock.js` di host YouTube saja &mdash; strip field iklan dari `ytInitialPlayerResponse`/`ytInitialData`, response fetch/XHR `/youtubei/v1/player|next`, sembunyikan selector iklan, mute/seek/klik skip. **Belum**: intersep jaringan di WKWebView/WebKitGTK (baru Windows); `$redirect`/`$removeparam` belum diterapkan |
| **Mods (rewritten Morphe/Xposed-style)** | `src/mods.rs`: runtime toggle per-mod tersimpan di `<data>/mods.json` (default semua aktif), script dihitung per-URL, atribut `data-fulgens-*` di `<html>` dipakai CSS/JS sehingga toggle off menonaktifkan efek saat re-inject. Bawaan: **`spotify-web`** (sembunyikan/mute/skip iklan + upsell di `open.spotify.com`), **`instaeclipse-web`** (sembunyikan post/story sponsored &amp; suggested, longgarkan copy/context menu di `instagram.com`), **`nexalloy-web`** (unlock copy/select/context menu untuk semua situs web). Command IPC `{"cmd":"set_mod_enabled","id":"...","enabled":bool}`; kartu Mods di Settings. **Ini tweak web yang ditulis ulang, bukan modul Xposed/LSPosed native** &mdash; desktop WebView2 tidak punya runtime hook native Android, dan shell Android/iOS belum ada |
| **TurboDL** (`fulgens-download`) | `DownloadEngine` multi-koneksi (HTTP Range, default 8, clamp `1..=16`) + resume + retry + journal di `<data>/turbo-dl`, target `<data>/downloads`; panel Downloads: tambah URL http(s) dengan koneksi paralel per-download (`connections` opsional, fallback config), Paste URL, pause/resume/cancel, remove (UI-only), buka folder, Copy URL, ticker 600 ms; live speed/ETA/connections. Limit kecepatan global di Settings (`speed_limit_kbps`, clamp `0..=1_048_576`, simpan saat blur/Enter) diterapkan ke engine saat startup |
| **HTTPS-only** | Config `privacy.https_only` (default `true`) ditegakkan di `apply_https_only` untuk navigasi (`navigate` dan `create_tab`); hanya `http://` yang di-upgrade ke `https://`. Switch di Settings + snapshot `https_only`. **Caveat**: klik link in-page (TabNav) belum ditulis ulang |
| **Reader mode** | `{ "cmd": "reader_mode" }` menyuntik overlay `#__fulgens_reader` + `<style id="__fulgens_reader_style">` yang bisa di-toggle; clone `article`/`main`/`body`, buang elemen non-konten dan atribut berbahaya; kolom baca 680 px; `Esc` menutup. **Caveat**: `<style>` inline bisa diblokir CSP ketat (`style-src`) |
| **Vertical tabs** | Config `tabs.vertical_tabs` (default `false`); chrome WebView jadi sidebar kiri full-height 240 px (maks. 50% lebar window), content pindah ke kanan lewat `layout_rects`/`relayout`. Switch di Settings + aksi palette |
| **Split view** | Config `tabs.split_view` (default `false`); tab aktif di kiri, tab berikutnya (wrap) di kanan dengan gap 1 px lewat `split_content_rects`/`split_pair`; fallback satu pane jika tab &lt; 2. Switch di Settings + aksi palette |
| **i18n** | Fluent **135 key** (`locales/en/main.txt` + `locales/id/main.txt`), locale `en` + `id`, di-serve lewat `fulgens://localhost/i18n.json` dan snapshot chrome. 6 key baru alpha.7: `shields-zap`, `shields-zap-hint`, `shields-refreshing`, `mods-title`, `mods-hint`, `mods-empty` |
| **Distribusi** | CI (`.github/workflows/ci.yml`, matrix Ubuntu/Windows/macOS: fmt, clippy `-D warnings`, test, build release) + release workflow (tag `v*`: ZIP Windows flat + `WebView2Loader.dll`, DMG macOS universal, tar.gz + `.deb` Linux, **raw executable** Windows exe + `WebView2Loader.dll` + Linux ELF + macOS Mach-O universal dengan sidecar `.sha256` yang di-stage otomatis, SBOM CycloneDX best-effort, `SHA256SUMS`, GitHub Release rilis normal `prerelease=false`). Tes lokal alpha.7: `fulgens` 43, `fulgens-core` 19, `fulgens-download` 32 + 2 doctest, `fulgens-shields` 23 + 1 doctest; `fmt --check`, `clippy -D warnings`, `node --check` (app.js, zapper.js, youtube_adblock.js) bersih. Rilis `v0.3.0-alpha.7` (release id `499375798`) berisi 18 aset; hash ZIP Windows `5e5a46cbc4b5c25704bed10135ebb1575734d8d8be9054004f6002ca3d0f8393`. Raw Linux ELF sempat hilang dari artifact CI karena `build-tar.sh` memakai path staging yang sama dengan file raw; sudah diunggah via API dan `build-tar.sh` diperbaiki di `main` (staging `.stage-<nama>`), detail di [CHANGELOG](CHANGELOG.md) |

**Belum ada (menuju target docs v1.0):**

- Shell/paket native **Android &amp; iOS**, dan runtime **Xposed/LSPosed native** &mdash; belum ada folder `android/` atau `ios/`, release workflow belum punya job mobile. Mods alpha.7 hanya tweak web yang disuntikkan ke halaman.
- Tab groups, workspaces, screenshot.
- History SQLite FTS (masih `library.json`, dibatasi 200 entri).
- Signed auto-update (Ed25519), code signing/notarization publik, MSIX, Flatpak, AppImage, rilis winget resmi (manifest winget di repo dipatok ke versi rilis, belum diajukan ke winget-pkgs).
- Intersep jaringan tetap Windows/WebView2 saja; build macOS/Linux belum memblokir request jaringan. `$redirect`/`$removeparam` belum ada; remove download masih UI-only.
- Selector/cosmetic yang disuntikkan setelah load bisa melewatkan elemen dinamis paling awal (initialization script membantu untuk dokumen awal). Mod web bergantung pada struktur DOM situs target yang bisa berubah kapan saja.
- HTTPS-only belum menulis ulang klik link in-page (TabNav); reader mode memakai `<style>` inline yang bisa diblokir CSP ketat.
- Vertical tabs dan split view tercakup unit test geometrinya, tetapi render CSS sidebar/pane belum diverifikasi visual di WebView sungguhan. UI baru Shields/zapper/Mods juga baru diverifikasi statis + unit test.
- Artefak macOS/Linux dibangun CI dan belum pernah dijalankan langsung di mesin macOS/Linux; host pengembangan ini Windows.

**Build & jalan (Windows, toolchain GNU):**

```powershell
cargo +stable-x86_64-pc-windows-gnu fmt --all -- --check
cargo +stable-x86_64-pc-windows-gnu clippy --workspace --all-targets -- -D warnings
cargo +stable-x86_64-pc-windows-gnu test --workspace
cargo +stable-x86_64-pc-windows-gnu build --release --workspace
# salin WebView2Loader.dll (x64) ke folder yang sama dengan fulgens.exe, lalu:
.\target\release\fulgens.exe
```

**Install (Windows, per-user):** unduh `fulgens-0.3.0-alpha.7-windows-x64.zip` dari [rilis `v0.3.0-alpha.7`](https://github.com/Giggs1909/fulgens/releases/tag/v0.3.0-alpha.7) (dibangun Release workflow; verifikasi dengan `Get-FileHash .\fulgens-0.3.0-alpha.7-windows-x64.zip -Algorithm SHA256` lalu cocokkan dengan aset `.zip.sha256`/`SHA256SUMS` di halaman rilis), ekstrak ZIP-nya (6 file flat: `fulgens.exe`, `WebView2Loader.dll`, `README.md`, `LICENSE`, `THIRD_PARTY_NOTICES.md`, `CHANGELOG.md`), salin `packaging\windows\install.ps1` dan `uninstall.ps1` ke folder hasil ekstrak (skrip installer tidak ikut di ZIP), lalu jalankan dari folder itu:

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File .\install.ps1
# atau jalankan langsung dari repo: powershell -NoProfile -ExecutionPolicy Bypass -File packaging\windows\install.ps1 -SourceDir <folder hasil ekstrak>
```

Install per-user menyalin file ke `%LOCALAPPDATA%\Programs\Fulgens`, membuat shortcut Start Menu (opsional Desktop), dan menambah entri uninstall HKCU; uninstall lewat Settings &gt; Apps atau `uninstall.ps1` (`-RemoveData` untuk menghapus `%APPDATA%\Fulgens`). Jalur **Inno Setup** (`packaging/windows/fulgens.iss`) dan **winget** (`packaging/windows/winget/`) disiapkan untuk rilis resmi yang sudah ditandatangani; manifest winget masih di repo dan belum disubmit ke winget-pkgs. Build CI macOS (`.dmg` universal) dan Linux (`.tar.gz` + `.deb`) memakai skrip di `packaging/`; belum ada signing/store distribution: build dev tidak ditandatangani, dan rilis publik tetap butuh signing resmi (SmartScreen/Gatekeeper/Play Protect tidak di-bypass).

**Eksekusi langsung (raw, tanpa zip):** 4 file mentah ada di [rilis `v0.3.0-alpha.7`](https://github.com/Giggs1909/fulgens/releases/tag/v0.3.0-alpha.7) dan diterbitkan otomatis oleh Release workflow bersama sidecar `.sha256` masing-masing:

| Berkas | Platform |
| --- | --- |
| `fulgens-0.3.0-alpha.7-windows-x64.exe` | Windows x64 (PE x64) |
| `fulgens-0.3.0-alpha.7-windows-x64-WebView2Loader.dll` | Windows x64 (DLL pendamping wajib di folder yang sama dengan exe) |
| `fulgens-0.3.0-alpha.7-linux-x64` | Linux x64 (ELF 64-bit x86-64) |
| `fulgens-0.3.0-alpha.7-macos-universal` | macOS universal (Mach-O fat) |

- **Windows x64 (raw):** taruh exe dan `WebView2Loader.dll` di folder yang sama, lalu jalankan exe-nya; butuh WebView2 Runtime. Exe ini adalah `fulgens.exe` yang sama dengan yang ada di dalam ZIP.
- **Linux x64 (raw):** `chmod +x fulgens-0.3.0-alpha.7-linux-x64` lalu jalankan; butuh GTK 3 + WebKitGTK 4.1 (`libgtk-3-0`, `libwebkit2gtk-4.1-0`). Binary ELF-nya sama dengan yang ada di `tar.gz`; `tar.gz`/`.deb` tetap jalur lengkap untuk bundle + integrasi desktop.
- **macOS universal (raw):** `chmod +x fulgens-0.3.0-alpha.7-macos-universal` lalu jalankan; binary Mach-O fat universal yang diekstrak dari `Fulgens.app` (ad-hoc signed karena CI tidak punya signing identity; belum notarized). Gatekeeper bisa memblokir karena karantina &mdash; pakai DMG untuk install normal atau izinkan eksplisit; DMG tetap jalur install normal.
- Unduhan raw ELF/Mach-O bisa kehilangan bit executable setelah diunduh, jadi `chmod +x` wajib di Linux/macOS. Tiap raw file punya sidecar `.sha256` sendiri; `SHA256SUMS` mencakup 9 berkas utama (tanpa sidecar dan tanpa `SHA256SUMS`).

**Aset rilis `v0.3.0-alpha.7`** ([halaman rilis](https://github.com/Giggs1909/fulgens/releases/tag/v0.3.0-alpha.7), 18 berkas: 9 berkas utama + 8 sidecar `.sha256` + `SHA256SUMS`):

| Berkas | Ukuran (byte) | SHA-256 |
| --- | ---: | --- |
| `fulgens-0.3.0-alpha.7-windows-x64.zip` | 2.373.815 | `5e5a46cbc4b5c25704bed10135ebb1575734d8d8be9054004f6002ca3d0f8393` |
| `fulgens-0.3.0-alpha.7-windows-x64.exe` | 4.820.992 | `2d553123c305d6d031eb19f99d68d8d450b2c6278aabab324344057ffee357c9` |
| `fulgens-0.3.0-alpha.7-windows-x64-WebView2Loader.dll` | 160.880 | `86545b66cdb0603bc26b626fb9ad610cb6e71f28d468f5ea66df23b03dda96d5` |
| `fulgens-0.3.0-alpha.7-linux-x64` | 5.438.032 | `66d3515bca5adb193c5910562f29a28457fd9a02f4b09d41eca8e8dda95e1423` |
| `fulgens-0.3.0-alpha.7-linux-x64.tar.gz` | 2.535.788 | `5115bb0d3e2031dafdc584ba65cdad590745eda5261663ea047460192f9da6ea` |
| `fulgens_0.3.0-alpha.7_amd64.deb` | 2.354.730 | `f520be7d11a92e85be4636080cb3358e6267d3a671e5684bea3e095db1ca0cae` |
| `fulgens-0.3.0-alpha.7-macos-universal` | 9.542.160 | `126dbd8bb6fdd0c60b916062eadf21b64d75cbdb568b117aa748419eb0296908` |
| `fulgens-0.3.0-alpha.7-macos-universal.dmg` | 5.850.682 | `7708d99d01585c3d3361fac93413d358072920ce86c4d02f2103969ec2057af5` |
| `fulgens-0.3.0-alpha.7-sbom.cdx.json` | 278.236 | `56054ced2d987c4504d2263e123ae9903dcfe98b9fe62e1ed81819ca4ee234a6` |
| `SHA256SUMS` (sha256 berkasnya) | 942 | `5ca8f8b1c03f18ced78d767f6a60fbc0711fda362588b93606e0ecf7b6b93ce0` |

Delapan sidecar `.sha256` menyertai tiap berkas utama selain `SHA256SUMS`; `SHA256SUMS` mencakup 9 berkas utama. Raw Linux ELF ditambahkan via API setelah CI karena bug staging di `build-tar.sh` (sudah diperbaiki di `main`); isinya identik dengan binary di dalam `.tar.gz` dan cocok dengan sidecar `fulgens-0.3.0-alpha.7-linux-x64.sha256`. Detail lengkap di [CHANGELOG.md](CHANGELOG.md).

Detail perubahan per rilis ada di [CHANGELOG.md](CHANGELOG.md).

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
| **Universal** | Target Windows x64/ARM64, macOS universal, Linux x64/ARM64, Android multi-ABI, iOS; UI multi-bahasa (Fluent i18n, 135 key en/id). Pipeline CI + rilis desktop 3 OS (Ubuntu/Windows/macOS) sudah ada; baru Windows yang terverifikasi lokal, mobile belum ada |
| **Resmi** | Target: signing, notarization, MSIX/AAB/IPA, winget/Flathub/Play/App Store &mdash; **tanpa bypass keamanan**. Di alpha ini belum ada signing/notarization; build dev tidak ditandatangani dan jalur packaging disiapkan untuk rilis resmi |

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
