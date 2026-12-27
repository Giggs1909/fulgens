<div align="center">
  <img src="assets/fulgens-512.png" alt="Fulgens" width="132" height="132">
  <h1>Fulgens</h1>
  <p><strong>Browser Rust yang ringan, cepat, dan punya cakar.</strong><br>
  Shields di semua OS &middot; TurboDL &middot; UI magnetik yang tenang &middot; target 5 OS (desktop dulu).</p>
  <p><a href="https://github.com/Giggs1909/fulgens/releases/latest"><strong>Download Fulgens (rilis terbaru)</strong></a> &middot;
  <a href="https://github.com/Giggs1909/fulgens/releases/download/v0.3.0-alpha.5/fulgens-0.3.0-alpha.5-windows-x64.zip">Windows x64 ZIP (v0.3.0-alpha.5)</a> &middot;
  <a href="https://github.com/Giggs1909/fulgens/releases/tag/v0.3.0-alpha.5">macOS DMG, Linux tar.gz/.deb, SBOM (v0.3.0-alpha.5)</a></p>
  <p><sub>Rilis terbaru yang sudah terbit: <code>v0.3.0-alpha.5</code>. <code>v0.3.0-alpha.6</code> belum lolos CI/release, jadi semua tautan unduhan di sini masih ke alpha.5.</sub></p>
</div>

> **Status: alpha (`v0.3.0-alpha.6`, belum dirilis).** Fulgens dibangun **dari nol** sebagai proyek Rust baru di repo
> `Giggs1909/fulgens` &mdash; tidak ada basis kode lama yang di-fork atau diimpor. Shell desktop, Shields
> runtime, TurboDL download engine (koneksi paralel per-download, limit kecepatan global, paste URL, speed/ETA/connections
> live), panel chrome, HTTPS-only mode, reader mode, vertical tabs, split view, dan pipeline build/paket desktop sudah
> jalan dan terverifikasi lokal; CI/release `v0.3.0-alpha.6` belum dijalankan, unduhan terbaru tetap `v0.3.0-alpha.5`.
> Lihat [Status](#status-v030-alpha6).

## Status v0.3.0-alpha.6

| Area | Kondisi |
| --- | --- |
| **Shell desktop** (`tao` + `wry`) | Jalan: 1 window (lebar minimum 480 px), chrome WebView + 1 child WebView per tab, restore sesi (`session.json`), omnibox (URL / pencarian DuckDuckGo + saran dari history/bookmarks yang bisa dinavigasi keyboard), tab baru/tutup/pindah, buka lagi tab tertutup (`reopen_tab`, stack in-memory newest-first maks. 25), back/forward/reload, find-in-page (`find_in_page { text, forward }`, `forward` default `true`), tema Dark/Light/AMOLED tersimpan di config; snapshot chrome memuat field `closed` |
| **Chrome UI** | Toolbar + 4 panel: **Shields**, **Downloads**, **Library** (bookmarks + history di `library.json`), **Settings** (tema, zoom 50&ndash;300%, print, DevTools, tidurkan tab, tutup tab, hapus data penjelajahan, switch **HTTPS-only** `#https-only-toggle`, **vertical tabs** `#vertical-tabs-toggle`, **split view** `#split-view-toggle`). Tombol toolbar **Reader mode** (`#reader-button`). **Command palette** (`Ctrl/Cmd+K`): 23 aksi (termasuk **Reader mode**, **Toggle vertical tabs**, **Toggle split view**) + tab terbuka + halaman bookmarks/history. **Saran omnibox** dari history/bookmarks, keyboard-navigable, tampil sebagai shelf di dalam bar chrome 81 px (WebView halaman mulai di bawahnya). **Find bar** (`Ctrl/Cmd+F`) memakai `window.find` lewat `{cmd:"find_in_page"}`. **Reopen closed tab** (`Ctrl/Cmd+Shift+T`). Baris download punya tombol **Copy URL**. Panel Downloads punya selector **Parallel connections** (`#download-connections`, opsi `1`/`2`/`4`/`8`/`16`, default `8`), tombol **Paste URL** (`#download-paste`, clipboard `readText`, hanya http/https, fallback fokus/select), dan tiap baris menampilkan speed (`bytes_per_sec` + `/s`), ETA (`mm:ss`/`h:mm:ss`, saat running), serta jumlah koneksi. Panel Settings punya input **Download speed limit** (`#speed-limit-input`, KB/s, `0` = unlimited, clamp `0..=1_048_576`, tersimpan saat blur/Enter). Shortcut: `Ctrl/Cmd+T` tab baru, `Ctrl/Cmd+W` tutup tab, `Ctrl/Cmd+L` omnibox, `Ctrl/Cmd+D` bookmark, `Ctrl/Cmd+Shift+Z` sleep tab, `Ctrl/Cmd+Shift+B`/`Ctrl/Cmd+H` library, `Ctrl/Cmd+J` downloads, dll. **Responsif** sampai window minimum 480 px (aturan kompak di &le;720 / &le;520 / &le;480; semua kontrol tetap terjangkau, tidak ada tombol toolbar yang disembunyikan) |
| **Shields runtime** (`fulgens-shields`) | EasyList + EasyPrivacy dari cache/refresh HTTP di background, policy per-situs Off/Relaxed/Standard/Strict (`shields/policy.json`), statistik blocked/lists/updated di panel. **Intersep jaringan (Windows/WebView2)**: tiap tab pasang handler `WebResourceRequested` (semua resource context) &mdash; request `http(s)` dicek lewat `ShieldsRuntime::check_request` dengan level efektif per-situs, yang diblokir dijawab `403 Forbidden` kosong, URL internal `fulgens://` dilewati; counter blocked naik dan panel Shields refresh live selama terbuka (throttle ~250 ms). **Cosmetic (semua platform)**: saat `PageLoadEvent::Finished`, halaman `http(s)` disuntik `<style id="__fulgens_cosmetic">` (satu rule `selector { display: none !important; }` per hide selector) + scriptlet dalam `try/catch`. **Belum**: intersep jaringan di WKWebView (macOS/iOS) dan WebKitGTK (Linux) &mdash; baru Windows; cosmetic masih setelah load (belum before-paint); `$redirect`/`$removeparam` belum diterapkan &mdash; baru blocking |
| **TurboDL** (`fulgens-download`) | `DownloadEngine` multi-koneksi (HTTP Range 8/16, default 8) + resume + retry + journal di `<data>/turbo-dl`, target `<data>/downloads`, library cap 200; panel Downloads: tambah URL http(s) dengan pilihan koneksi paralel per-download (`#download-connections`, `1`/`2`/`4`/`8`/`16` default `8`; IPC `download_add` menerima `connections` opsional, fallback ke config `downloads.max_connections`, clamp `1..=MAX_CONNECTIONS` = 16), tombol **Paste URL** (`#download-paste`), pause/resume/cancel, remove (UI-only, engine belum punya API hapus), buka folder, **Copy URL** per baris, progres via ticker 600 ms, plus info live per baris: speed (`bytes_per_sec` + `/s`), ETA (`mm:ss`/`h:mm:ss`, running saja), dan jumlah koneksi. Limit kecepatan global di Settings (`#speed-limit-input`, KB/s `0` = unlimited, clamp `0..=1_048_576`, simpan saat blur/Enter; IPC `{"cmd":"set_speed_limit","kbps":512}`; `config.downloads.speed_limit_kbps` serde default `0` untuk config lama) diterapkan ke `DownloadEngine::set_speed_limit` saat startup. Snapshot chrome memuat top-level `speed_limit_kbps`; tiap download memuat `connections` + `bytes_per_sec` |
| **HTTPS-only** | Config `privacy.https_only` (default `true`, tersimpan di `config.json`) ditegakkan di `src/main.rs` lewat `apply_https_only(url, enabled)`: hanya URL `http://` yang di-upgrade ke `https://`; `https://`, `fulgens://`, `about:`, `file:`, dan query pencarian tidak diubah. Dipanggil di `App::navigate` (setelah `resolve_input`) dan di awal `App::create_tab`. Command IPC `{ "cmd": "set_https_only", "enabled": bool }`; snapshot chrome memuat field `https_only`; switch di panel Settings (`#https-only-toggle`, `role="switch"`), state JS `state.httpsOnly` default `true`. **Caveat**: klik link in-page yang dilaporkan lewat TabNav belum ditulis ulang |
| **Reader mode** | Command IPC `{ "cmd": "reader_mode" }` menyuntik `reader_mode_script()` ke tab aktif lewat `webview.evaluate_script`: overlay `#__fulgens_reader` + `<style id="__fulgens_reader_style">` yang bisa di-toggle. Memilih `article`/`main`/`body`, meng-clone lalu membuang `script`, `style`, `nav`, `aside`, `footer`, `header`, `form`, `iframe`, `svg`, `button`, `canvas`, `video`, `audio` serta atribut `on*`/`javascript:`; kolom baca 680 px terpusat (18 px/1.7, `#f7f4ee` di `#1c1c1c`), judul + tombol Exit, `Esc` menutup dan memulihkan overflow; dibungkus `try/catch`. UI: tombol toolbar `#reader-button` (ikon buku terbuka) + aksi command palette `palette_action_reader`. **Caveat**: `<style>` inline bisa diblokir CSP ketat (`style-src`); overlay tetap terpasang tapi styling bisa terdegradasi |
| **Vertical tabs** | Setting `tabs.vertical_tabs` (default `false`, `crates/fulgens-core/src/config.rs`). Saat aktif, chrome WebView menjadi sidebar kiri full-height selebar 240 px (dibatasi 50% lebar window) dan content WebView di kanannya lewat `layout_rects`/`relayout`; command IPC `{ "cmd": "set_vertical_tabs", "enabled": true }`; snapshot chrome memuat field `vertical_tabs`; switch `#vertical-tabs-toggle` di Settings + aksi palette. Layout sidebar ada di `src/chrome/app.css` (`body.vertical-tabs`). **Caveat**: CSS sidebar belum dites visual di WebView sungguhan; unit test memverifikasi geometrinya |
| **Split view** | Setting `tabs.split_view` (default `false`). Tab aktif di separuh kiri, tab berikutnya dalam urutan (wrap ke awal) di separuh kanan dengan gap 1 px lewat `split_content_rects`/`split_pair`; kalau tab kurang dari 2, kembali ke tampilan satu pane. Command IPC `{ "cmd": "set_split_view", "enabled": true }`; snapshot chrome memuat field `split_view`; switch `#split-view-toggle` di Settings + aksi palette. **Caveat**: belum dites visual; companion bersifat posisional (semua tab di `App::tabs`, termasuk yang live/sleeping); panel overlay menyembunyikan kedua pane |
| **i18n** | Fluent 129 key (`locales/en/main.txt` + `locales/id/main.txt`), locale `en` + `id`, di-serve lewat `fulgens://localhost/i18n.json` dan snapshot chrome |
| **Distribusi** | CI (`.github/workflows/ci.yml`, matrix Ubuntu/Windows/macOS: fmt, clippy `-D warnings`, test, build release) + release workflow (tag `v*`: ZIP Windows flat + `WebView2Loader.dll`, DMG macOS universal, tar.gz + `.deb` Linux, SBOM CycloneDX best-effort, `SHA256SUMS`, GitHub Release published sebagai rilis normal agar tampil di sidebar repo; label alpha/beta tetap di tag dan judul) + skrip di `packaging/{windows,macos,linux}` dan `scripts/make-icns.py`. Build GNU Windows (`x86_64-pc-windows-gnu`) butuh `WebView2Loader.dll` di samping `fulgens.exe` (disertakan di ZIP release). Tes lokal alpha.6: `fulgens` 41, `fulgens-core` 19, `fulgens-download` 32 + 2 doctest, `fulgens-shields` 21 + 1 doctest; `fmt`/`clippy -D warnings`/`node --check` bersih. CI dan release workflow untuk `v0.3.0-alpha.6` **belum dijalankan** (belum ada run id, hash, atau ukuran aset alpha.6). Rilis terakhir yang sudah terbit dan hijau adalah `v0.3.0-alpha.5`: CI run `52071603812` (`main`, commit `7972e20`), CI tag run `52071607496`, dan release run `52071607489` menerbitkan rilis `v0.3.0-alpha.5` sebagai rilis normal (`prerelease=false`) dengan 10 aset hasil build CI. **Belum**: signing/notarization, MSIX/Flatpak/AppImage terbit, paket mobile |

**Belum ada (menuju target docs v1.0):**

- Shell/paket native **Android &amp; iOS** &mdash; belum ada folder `android/` atau `ios/`, release workflow belum punya job mobile.
- Tab groups, workspaces, screenshot.
- History SQLite FTS (masih `library.json`, dibatasi 200 entri).
- Signed auto-update (Ed25519), code signing/notarization publik, MSIX, Flatpak, AppImage, rilis winget resmi (manifest winget di repo masih dipatok ke ZIP rilis `v0.3.0-alpha.5`, sha256 `59aab5f5…`, dan baru perlu di-update setelah rilis `v0.3.0-alpha.6` menerbitkan ZIP baru; belum diajukan ke winget-pkgs).
- CI (`ci.yml`: fmt, clippy `-D warnings`, test, build release) hijau di **Ubuntu, Windows, dan macOS** untuk rilis `v0.3.0-alpha.5` (commit `7972e20`, run `52071603812` di `main` dan run `52071607496` di tag `v0.3.0-alpha.5`). Release workflow run `52071607489` sukses dan otomatis menerbitkan rilis `v0.3.0-alpha.5` sebagai rilis normal (`prerelease=false`) dengan 10 aset hasil build CI (ZIP Windows x64, DMG macOS universal, tar.gz + `.deb` Linux, SBOM CycloneDX, `SHA256SUMS`, dan file `.sha256` pendamping). CI/release `v0.3.0-alpha.6` belum dijalankan &mdash; belum ada artefak alpha.6. Yang ter-build dan dites langsung di host Windows ini tetap hanya build Windows; artefak macOS/Linux dibangun CI dan belum pernah dijalankan langsung di mesin macOS/Linux.
- Intersep jaringan tetap Windows/WebView2 saja; injeksi cosmetic berjalan setelah load (`PageLoadEvent::Finished`); `$redirect`/`$removeparam` belum ada; remove download masih UI-only.
- HTTPS-only belum menulis ulang klik link in-page (TabNav); reader mode menyuntik `<style>` inline yang bisa diblokir CSP ketat (`style-src`) &mdash; overlay tetap terpasang tapi styling bisa terdegradasi.
- Vertical tabs dan split view: layout dan geometrinya tercakup unit test (`layout_rects`, `split_content_rects`, `split_pair`), tetapi render CSS sidebar dan pane split belum diverifikasi visual di WebView sungguhan.
- UI TurboDL baru (selector `#download-connections`, input `#speed-limit-input`, tombol `#download-paste`, baris speed/ETA/connections) juga belum dites visual di WebView sungguhan; limit kecepatan global disimpan saat blur/Enter; ETA dihitung per tick dari `bytes_per_sec` sehingga bisa naik-turun antar tick; koneksi paralel dibatasi `1..=16` (`MAX_CONNECTIONS`).

**Build & jalan (Windows, toolchain GNU):**

```powershell
cargo +stable-x86_64-pc-windows-gnu test --workspace
cargo +stable-x86_64-pc-windows-gnu build --release --workspace
# salin WebView2Loader.dll (x64) ke folder yang sama dengan fulgens.exe, lalu:
.\target\release\fulgens.exe
```

**Install (Windows, per-user):** catatan: `v0.3.0-alpha.6` belum dirilis (CI/release belum jalan), jadi paket yang tersedia sekarang tetap `fulgens-0.3.0-alpha.5-windows-x64.zip`; unduh dari [rilis `v0.3.0-alpha.5`](https://github.com/Giggs1909/fulgens/releases/tag/v0.3.0-alpha.5) (dibangun Release workflow; sha256 ZIP `59aab5f515c110aaf14c64173a52284db28be1d903074332993a603ddf83dc96` atau `59aab5f5…`; verifikasi dengan `Get-FileHash .\fulgens-0.3.0-alpha.5-windows-x64.zip -Algorithm SHA256` lalu cocokkan dengan file `.sha256`/`SHA256SUMS` yang menempel di rilis), ekstrak ZIP-nya, salin `packaging\windows\install.ps1` dan `uninstall.ps1` ke folder hasil ekstrak (skrip installer tidak ikut di ZIP), lalu jalankan dari folder itu:

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File .\install.ps1
# atau jalankan langsung dari repo: powershell -NoProfile -ExecutionPolicy Bypass -File packaging\windows\install.ps1 -SourceDir <folder hasil ekstrak>
```

Install per-user menyalin file ke `%LOCALAPPDATA%\Programs\Fulgens`, membuat shortcut Start Menu (opsional Desktop), dan menambah entri uninstall HKCU; uninstall lewat Settings &gt; Apps atau `uninstall.ps1` (`-RemoveData` untuk menghapus `%APPDATA%\Fulgens`). Jalur **Inno Setup** (`packaging/windows/fulgens.iss`) dan **winget** (`packaging/windows/winget/`, `InstallerSha256` sudah dipatok ke ZIP rilis `v0.3.0-alpha.5`, `59aab5f5…`; manifest masih di repo dan belum disubmit ke winget-pkgs) disiapkan untuk rilis resmi yang sudah ditandatangani. Build CI macOS (`.dmg` universal) dan Linux (`.tar.gz` + `.deb`) memakai skrip di `packaging/`; artefak macOS/Linux rilis `v0.3.0-alpha.5` sudah terbit di halaman rilis (dibangun CI, belum pernah dijalankan langsung di macOS/Linux). Belum ada signing/store distribution: build dev tidak ditandatangani, dan rilis publik tetap butuh signing resmi (SmartScreen/Gatekeeper/Play Protect tidak di-bypass).

Detail perubahan per rilis ada di [CHANGELOG.md](CHANGELOG.md).

## Kenapa Fulgens?

*Fulgens fulgens* = nama latin **red panda**. Filosofinya: kecil, lincah, dan punya cakar (Shields) &mdash;
bukan binatang terbesar di hutan, tapi yang paling efisien.

| Pilar | Isi |
| --- | --- |
| **Shields** | `adblock-rust` (Brave, Mozilla Public License 2.0) + EasyList/EasyPrivacy/uBO-compatible + filter list updater + blocking **network-level** (jalan di Windows/WebView2; WKWebView/WebKitGTK menyusul) + cosmetic filter di semua platform |
| **TurboDL** | Download engine Rust: HTTP Range multi-koneksi (pilih 1/2/4/8/16 per download), resume, queue, limit kecepatan global di Settings, checksum, media sniffing; desain clean-room dari IDM/FDM/Motrix/Gopeed tanpa menyalin kode proprietary/copyleft |
| **Feather** | Shell ~10&ndash;15 MB (runtime webview ikut OS), sleeping tabs, memory saver, cold start &lt; 300 ms |
| **Magnetic UI** | Animasi fisika (spring), snapping, hover magnetik halus, command palette (23 aksi + tab + bookmark/history), vertical tabs, split view, saran omnibox, find-in-page, chrome responsif sampai 480 px; GPU-composited; anti-AI-slop, aksesibel WCAG 2.2 AA |
| **Universal** | Windows x64/ARM64, macOS universal, Linux x64/ARM64, Android multi-ABI, iOS; UI multi-bahasa (Fluent i18n, 129 key en/id). Pipeline CI + rilis desktop 3 OS (Ubuntu/Windows/macOS) sudah hijau dan menghasilkan artefak untuk `v0.3.0-alpha.5` (alpha.6 belum dijalankan); baru Windows yang terverifikasi lokal, mobile belum ada |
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
| [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) | Atribusi dependency open source dan daftar filter runtime |
| [.github/workflows/](.github/workflows/) | CI desktop 3 OS (`ci.yml`) dan pipeline rilis tag `v*` (`release.yml`) |
| [packaging/](packaging/) | Skrip dan manifest paket desktop: Windows (zip, install per-user, Inno Setup, MSIX, winget), macOS (`Info.plist`, `.app`, DMG), Linux (`.desktop`, tar.gz, `.deb`, template Flatpak); lihat [packaging/README.md](packaging/README.md) |
| [scripts/](scripts/) | Utilitas build, termasuk `make-icns.py` untuk `assets/fulgens.icns` |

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

Icon: [`assets/fulgens-512.png`](assets/fulgens-512.png), PNG 16&ndash;512, [`assets/fulgens.ico`](assets/fulgens.ico), [`assets/fulgens.icns`](assets/fulgens.icns) (dibuat `scripts/make-icns.py`), [`assets/fulgens.svg`](assets/fulgens.svg) (wrapper gambar).

## Lisensi

MPL-2.0 &mdash; sama seperti Brave dan Servo. Lihat [LICENSE](LICENSE) dan [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
