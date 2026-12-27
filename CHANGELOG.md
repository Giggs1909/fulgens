# Changelog

Semua perubahan penting Fulgens dicatat di file ini. Format mengikuti
[Keep a Changelog](https://keepachangelog.com/id/1.1.0/) dan [Semantic Versioning](https://semver.org/).

## [0.3.0-alpha.7] - 2026-12-27

Shields di-upgrade dengan source adblock engine Rust milik Brave yang di-vendor ke repo, daftar default diperluas, refresh otomatis, zapper elemen, script YouTube, dan subsistem Mods gaya Morphe/Xposed yang ditulis ulang untuk WebView.

### Added

- **Brave adblock engine di repo**: source crate `adblock` 0.14.0 (upstream `https://github.com/brave/adblock-rust/`, commit `c69c8156e8eaa3bdf66545127e3c1915fe7dd7a9`, lisensi MPL-2.0) di-vendor di `vendor/adblock-rust/` dan di-exclude dari Cargo workspace; `crates/fulgens-shields/Cargo.toml` menautkannya lewat path dependency. Provenance dan catatan update ada di `vendor/adblock-rust/FULGENS-VENDOR.md`. Placeholder komentar di `vendor/adblock-rust/tests/` ditambahkan agar `cargo fmt --all` bisa me-resolve deklarasi `#[path = "../tests/..."]` dari paket crates.io; source library tidak diubah.
- **Shields default & refresh**: daftar default aktif kini EasyList + EasyPrivacy + uBlock Origin filters; AdGuard Base tetap opsional/nonaktif. `ShieldsRuntime::needs_refresh` memeriksa daftar remote yang enabled tapi belum ada cache, belum pernah di-fetch, atau lebih tua dari `DEFAULT_REFRESH_AGE_SECS` (86.400 detik); daftar lokal tanpa URL dilewati. Startup mengecek staleness, timer periodik 6 jam (`SHIELDS_TIMER_INTERVAL`) memicu refresh saat perlu, dan kegagalan fetch dilog (`RefreshStatus::Failed`).
- **Custom filters**: list `custom` ("Custom filters", `lists/list-custom.txt`) dan `ShieldsRuntime::append_custom_rule` dengan validasi non-kosong, satu baris, maksimal 1.024 byte, dedupe, lalu rebuild engine.
- **Zapper elemen**: tombol `#shields-zap` di panel Shields mengirim `{"cmd":"start_zapper"}`; panel ditutup dulu lalu `src/zapper.js` menyuntik overlay picker ke tab aktif (highlight box + label selector). Klik mengirim IPC `fulgens-zap:<selector>` ke shell (`UserEvent::ZapperPick`), Esc membatalkan; shell memvalidasi selector (maks 300 karakter, tanpa CR/LF/NUL), menambah `<host>##<selector>` ke custom list, dan re-inject cosmetic ke semua tab web.
- **YouTube adblock**: `src/youtube_adblock.js` hanya aktif di host `youtube.com`/subdomain/`youtu.be`; membersihkan `adPlacements`, `playerAds`, `adSlots`, `adBreakHeartbeatParams`, `adParams`, `adBreakParams` dari `ytInitialPlayerResponse`/`ytInitialData` dan response fetch/XHR `/youtubei/v1/player|next`, menyembunyikan selector iklan, serta mute/seek/klik tombol skip saat ad playing.
- **Subsistem Mods (rewritten Morphe/Xposed-style)**: `src/mods.rs` (`ModsRuntime`, `ModView`) memuat/menyimpan toggle di `<data>/mods.json` (default semua aktif) dan menghasilkan script per URL. Tiga mod bawaan: `spotify-web` (sembunyikan/mute/skip iklan + upsell di `open.spotify.com`), `instaeclipse-web` (sembunyikan post/story sponsored & suggested, longgarkan copy/context menu di `instagram.com`), dan `nexalloy-web` (unlock copy/select/context menu di semua situs). Efek memakai atribut `data-fulgens-*` di `<html>` sehingga mematikan toggle langsung menonaktifkan efek saat re-inject.
- **UI Chrome**: badge jumlah request diblokir di `#shields-button`, status `Refreshing lists…` + tombol refresh disabled saat refresh, tombol + hint zapper di panel Shields, dan kartu "Mods" di panel Settings (`#mods-list`) dengan switch per-mod yang mengirim `{"cmd":"set_mod_enabled","id":"...","enabled":bool}`.
- **i18n**: 6 key Fluent baru &mdash; `shields-zap`, `shields-zap-hint`, `shields-refreshing`, `mods-title`, `mods-hint`, `mods-empty` &mdash; di `locales/en/main.txt` dan `locales/id/main.txt`; `I18N_KEYS` menjadi 135 key.
- **Test baru**: unit test `ModsRuntime` (persistensi toggle, penolakan id tak dikenal, script per domain + toggle off), plus assertion parsing command `start_zapper` dan `set_mod_enabled`; `fulgens-shields` naik ke 23 test + 1 doctest (custom rule, `needs_refresh`, default list, skip list kosong).

### Changed

- Versi dinaikkan ke `0.3.0-alpha.7`.
- **Urutan request guard**: `build_tab` sekarang membangun WebView tanpa `.with_url`, menyuntik initialization script (YouTube + cosmetic + mods) dan IPC handler zapper lebih dulu, memasang request guard WebView2, baru memanggil `load_url`; request dokumen pertama ikut terfilter.
- **Injeksi berlapis**: initialization script berjalan sebelum script halaman; `PageLoadEvent::Finished` dan `ShieldsRefreshed`/perubahan mod/zapper melakukan re-inject ke tab; refresh memperbarui runtime dan cosmetic semua tab.
- `ShieldsView` mendapat field `refreshing`; snapshot chrome mendapat field `mods`; `App` menyimpan `mods::ModsRuntime`.
- `refresh_shields` melaporkan daftar yang gagal ke stderr tanpa menggagalkan refresh daftar lain.
- Release workflow kini men-stage dan mengunggah executable mentah Windows/Linux/macOS + sidecar `.sha256` otomatis untuk rilis berikutnya.

### CI & distribusi

- Rilis `v0.3.0-alpha.7` terbit 2026-12-27 (release id `499375798`, tag `v0.3.0-alpha.7` di commit `23f12ab`, `prerelease=false`); CI main `52087099445`, CI tag `52087105454`, dan Release `52087105467` semuanya sukses.
- 18 aset: 9 berkas utama (`windows-x64.exe`, `windows-x64-WebView2Loader.dll`, `windows-x64.zip`, `linux-x64`, `linux-x64.tar.gz`, `amd64.deb`, `macos-universal`, `macos-universal.dmg`, `sbom.cdx.json`) + 8 sidecar `.sha256` + `SHA256SUMS` (942 B).
- Hash utama: ZIP Windows `5e5a46cbc4b5c25704bed10135ebb1575734d8d8be9054004f6002ca3d0f8393`; raw Windows exe `2d553123c305d6d031eb19f99d68d8d450b2c6278aabab324344057ffee357c9`; raw Linux ELF `66d3515bca5adb193c5910562f29a28457fd9a02f4b09d41eca8e8dda95e1423`; raw macOS universal `126dbd8bb6fdd0c60b916062eadf21b64d75cbdb568b117aa748419eb0296908`; tar.gz `5115bb0d3e2031dafdc584ba65cdad590745eda5261663ea047460192f9da6ea`; `.deb` `f520be7d11a92e85be4636080cb3358e6267d3a671e5684bea3e095db1ca0cae`.
- Raw Linux ELF awalnya hilang dari artifact CI karena `packaging/linux/build-tar.sh` memakai `dist/fulgens-<versi>-linux-x64` sebagai direktori staging lalu `rm -rf`, menabrak file raw yang sudah di-stage; ELF diekstrak dari tarball, diverifikasi cocok dengan sidecar (`66d3515b…`), diunggah sebagai aset, dan `SHA256SUMS` di-regenerate (aset `SHA256SUMS` baru 942 B, sha256 file `5ca8f8b1c03f18ced78d767f6a60fbc0711fda362588b93606e0ecf7b6b93ce0`). Script diperbaiki di `main` dengan direktori staging tersembunyi `.stage-<nama>`.

### Known gaps

- **Native Xposed/LSPosed tidak bisa jalan di desktop WebView2**: tidak ada runtime hook native Android/iOS di repo ini (shell Android/iOS belum ada). Mods yang tersedia adalah tweak web yang ditulis ulang dan disuntikkan ke halaman; bukan modul Xposed native, sehingga tidak meng-hook proses aplikasi native Spotify/Instagram.
- Intersep request jaringan tetap Windows/WebView2 saja; build Linux/macOS belum memblokir request jaringan.
- Selector/cosmetic yang disuntikkan setelah load bisa melewatkan elemen dinamis paling awal (initialization script membantu untuk dokumen awal); `$redirect`/`$removeparam` belum diterapkan.
- Mod web bergantung pada selector/struktur DOM situs target yang bisa berubah kapan saja; toggle on/off memerlukan re-inject dan tidak menjamin semua iklan/aplikasi native tertangani.
- Belum ada signing/notarization, MSIX, Flatpak/AppImage terbit, winget resmi, auto-update bertanda tangan, atau paket mobile.

## [0.3.0-alpha.6] - 2026-12-27

TurboDL download manager di shell desktop mendapat kontrol koneksi paralel per-download, limit kecepatan global, tombol paste URL, dan info speed/ETA/connections live, plus 6 key Fluent baru.

### Added

- **Koneksi paralel per-download**: selector `#download-connections` di panel Downloads (opsi `1`/`2`/`4`/`8`/`16`, default `8`). Command IPC `download_add` menerima field opsional `connections` (`{"cmd":"download_add","url":"...","connections":4}`); tanpa field itu fallback ke config `downloads.max_connections`. Nilai di-clamp ke `1..=MAX_CONNECTIONS` (16) di `App::download_add`.
- **Limit kecepatan global**: input `#speed-limit-input` di panel Settings (KB/s, `0` = unlimited, clamp `0..=1_048_576`, disimpan saat blur/Enter). Command IPC `{"cmd":"set_speed_limit","kbps":512}`; nilai disimpan ke `config.downloads.speed_limit_kbps` (serde default `0` agar `config.json` lama tetap termuat) dan diterapkan ke TurboDL lewat `DownloadEngine::set_speed_limit` saat startup.
- **Paste URL**: tombol `#download-paste` membaca clipboard (`readText`), hanya menerima URL `http`/`https`, fallback fokus/select input kalau clipboard tidak tersedia atau gagal; tidak ada crash.
- **Info live di daftar Downloads**: tiap baris menampilkan kecepatan (`bytes_per_sec` + `/s`), ETA (`mm:ss` atau `h:mm:ss`, hanya saat status `running`), dan jumlah koneksi. Snapshot chrome mendapat field top-level `speed_limit_kbps`; tiap item download memuat `connections` dan `bytes_per_sec`.
- **i18n**: 6 key Fluent baru &mdash; `downloads-connections`, `downloads-eta`, `downloads-paste`, `downloads-add-connections`, `settings-speed-limit`, `settings-speed-limit-desc` &mdash; di `locales/en/main.txt` dan `locales/id/main.txt`.
- **Tes baru**: `download_add_command_parses_optional_connections`, `set_speed_limit_command_parses_kbps`, `download_view_exposes_connections_and_throughput` (root, `fulgens` 38 &rarr; 41), `speed_limit_kbps_defaults_to_zero_for_old_config_json`, dan `speed_limit_kbps_roundtrips_through_json` (`fulgens-core` 17 &rarr; 19). Total tes workspace: `fulgens` 41, `fulgens-core` 19, `fulgens-download` 32 + 2 doctest, `fulgens-shields` 21 + 1 doctest; `fmt`, `clippy -D warnings`, `node --check` bersih.

### Changed

- Versi dinaikkan ke `0.3.0-alpha.6`.
- i18n naik dari 123 ke 129 key Fluent di `locales/en/main.txt` dan `locales/id/main.txt` (`I18N_KEYS` panjang 129).
- Command palette tetap 23 aksi; tidak ada aksi palette baru.
- Snapshot chrome bertambah field top-level `speed_limit_kbps`; tiap download membawa `connections` dan `bytes_per_sec`.
- Distribusi `v0.3.0-alpha.6` kini juga menyertakan executable mentah (raw) Windows/Linux/macOS + sidecar `.sha256` (diunggah post-release via API ke release `499305572`).

### CI & distribusi

- **CI (`.github/workflows/ci.yml`)**: hijau di Ubuntu, Windows, dan macOS untuk commit `c589bb0` &mdash; run
  `52075777500` (branch `main`) dan run `52075781592` (tag `v0.3.0-alpha.6`).
- **Release (`.github/workflows/release.yml`)**: run `52075781763` sukses (job `meta` `161020733876`,
  `build-windows` `161020791870`, `build-macos` `161020791866`, `build-linux` `161020791941`, `release`
  `161026371134`) dan otomatis menerbitkan rilis `v0.3.0-alpha.6` sebagai rilis normal (`prerelease=false`,
  release id `499305572`) dengan 10 aset hasil build CI: ZIP Windows x64, DMG macOS universal, tar.gz + `.deb`
  Linux, SBOM CycloneDX, `SHA256SUMS`, dan 4 file `.sha256` pendamping. Setelah run itu selesai, 4 executable
  mentah (raw) + 4 sidecar `.sha256`-nya diunggah post-release via API ke release `499305572` (bukan hasil run
  CI `52075781763`), sehingga total rilis menjadi 18 aset: 9 berkas utama + 8 `.sha256` + `SHA256SUMS`.
- **Aset dan sha256** (ukuran dalam byte): ZIP Windows x64 `fulgens-0.3.0-alpha.6-windows-x64.zip`
  (2.352.590 B, sha256 `b99bdd31935ad066df486a647757b53f3935ee267b4b451ef14665ee54070eec`), DMG macOS
  universal `fulgens-0.3.0-alpha.6-macos-universal.dmg` (5.809.373 B, sha256
  `a6dafd0f7073eac22df43b0b4bca4385450ae7bfbbb4af760f30e40417b2d439`), tar.gz Linux x64
  `fulgens-0.3.0-alpha.6-linux-x64.tar.gz` (2.511.267 B, sha256
  `191c17fd7a5b08aaa16b8ba1951ceefbc29c6a5f115512fdc90e1970c73c0b0d`), `.deb`
  `fulgens_0.3.0-alpha.6_amd64.deb` (2.336.282 B, sha256
  `378dc49b54380f90147cffb7f26b494960bfb106fb497db72112df76a6d7d82a`), SBOM
  `fulgens-0.3.0-alpha.6-sbom.cdx.json` (278.323 B, sha256
  `1d085965690f2cc05f88a350db8bd9d97eb9b785f201edab13e529805587b564`), dan `SHA256SUMS` (942 B, asset id
  `951050757`, sha256 `080473fd43ce88ab7007b737b3413b8c13994e3e3c5317a6653d3b69cbef763b`). `SHA256SUMS`
  mencakup 9 berkas utama (tanpa `SHA256SUMS` dan sidecar `.sha256`); versi lama (517 B, asset id `951020258`,
  sha256 `37b1aafffb16cebaf8b2404be93112cc36430238ab5ba3774dc4bface38a97da`) dihapus/diganti.
- **Executable mentah (raw)**: `fulgens-0.3.0-alpha.6-windows-x64.exe` (4.774.912 B, sha256
  `619e49bad5a1cfd0e41bf4bb8ed0de73fcd8f3f4118062215108904e98efb028`; PE x64, sama dengan `fulgens.exe` di ZIP,
  butuh `WebView2Loader.dll` di folder yang sama + WebView2 Runtime),
  `fulgens-0.3.0-alpha.6-windows-x64-WebView2Loader.dll` (160.880 B, sha256
  `86545b66cdb0603bc26b626fb9ad610cb6e71f28d468f5ea66df23b03dda96d5`; DLL pendamping raw exe),
  `fulgens-0.3.0-alpha.6-linux-x64` (5.389.744 B, sha256
  `02992f7292c06bff83092b25691fc8a5b75da7387907f305112001a32c026106`; ELF 64-bit x86-64, sama dengan binary di
  `tar.gz`, butuh `chmod +x` + GTK 3/WebKitGTK 4.1), dan `fulgens-0.3.0-alpha.6-macos-universal` (9.460.016 B,
  sha256 `1fd9dfebce9c039b683dab772d5795750c04870044d314c30d222dd922f57e83`; Mach-O fat universal hasil ekstrak
  `Fulgens.app`, ad-hoc signed karena CI tanpa signing identity, butuh `chmod +x`; Gatekeeper bisa memblokir
  karena karantina &mdash; DMG tetap jalur install normal). Unduhan raw ELF/Mach-O kehilangan bit executable
  sehingga `chmod +x` wajib; masing-masing raw file punya sidecar `.sha256` (total 8 sidecar untuk 8 berkas
  utama non-SBOM).
- **Workflow rilis**: `.github/workflows/release.yml` diperbarui agar Release run berikutnya men-stage dan
  mengunggah executable mentah (Windows exe + `WebView2Loader.dll`, Linux ELF, macOS Mach-O universal) beserta
  sidecar `.sha256` secara otomatis; run `52075781763` untuk alpha.6 tetap menerbitkan 10 aset awal.
- **Verifikasi ZIP Windows**: diunduh ulang dari rilis, sha256 cocok dengan file `.sha256` dan `SHA256SUMS`;
  6 file flat (`fulgens.exe`, `WebView2Loader.dll`, `README.md`, `LICENSE`, `THIRD_PARTY_NOTICES.md`,
  `CHANGELOG.md`). Release body di-PATCH dengan catatan rilis Indonesia (4.177 karakter).
- **Winget & manifest statis**: manifest di `packaging/windows/winget/` dipatok ke `0.3.0-alpha.6`;
  `InstallerSha256` diisi dari aset `fulgens-0.3.0-alpha.6-windows-x64.zip.sha256`
  (`b99bdd31935ad066df486a647757b53f3935ee267b4b451ef14665ee54070eec`). `fulgens.iss`, `install.ps1`,
  `Info.plist`, Flatpak manifest (tag `v0.3.0-alpha.6`), `AppxManifest.xml`, dan `packaging/README.md`
  ikut di-pin ke alpha.6. Belum disubmit ke winget-pkgs.
- Fakta rilis `v0.3.0-alpha.5` (CI run `52071603812`/`52071607496`, release run `52071607489`, release id
  `499270632`, sha256 ZIP `59aab5f5…`) tetap historis untuk alpha.5 dan tidak berubah.

### Known gaps

- `cargo test --workspace`, `fmt`, `clippy -D warnings`, dan `node --check` bersih di host Windows, tetapi UI baru
  (selector koneksi, input limit kecepatan, tombol paste, baris speed/ETA/connections) baru diverifikasi statis
  dan unit test, belum dites visual di WebView sungguhan.
- Limit kecepatan global disimpan saat blur/Enter (bukan tiap ketikan); nilai di atas `1_048_576` KB/s di-clamp.
- ETA dihitung per tick dari `bytes_per_sec` snapshot, jadi bisa naik-turun antar tick.
- Koneksi paralel per-download dibatasi `1..=16` (`MAX_CONNECTIONS`); default selector `8`, fallback ke `downloads.max_connections` kalau `connections` tidak dikirim.
- Artefak macOS/Linux dibangun CI dan hash-nya cocok, belum dijalankan di mesin macOS/Linux; belum ada
  signing/notarization (build dev belum ditandatangani; SmartScreen/Gatekeeper tetap muncul).
- 4 raw executable + 4 sidecar `.sha256` diunggah post-release via API ke release `499305572` (release run
  `52075781763` menerbitkan 10 aset awal). Raw Windows butuh `fulgens-0.3.0-alpha.6-windows-x64-WebView2Loader.dll`
  di folder yang sama + WebView2 Runtime; raw Linux butuh `chmod +x` + GTK 3/WebKitGTK 4.1; raw macOS butuh
  `chmod +x` dan bisa diblokir Gatekeeper (ad-hoc signed, belum notarized; DMG tetap jalur install normal).
  Raw Linux/macOS belum dijalankan langsung di mesinnya.
- Masih belum: tab groups/workspaces, screenshot, history SQLite FTS, auto-update bertanda tangan (Ed25519),
  signing/notarization, aplikasi Android/iOS, rilis winget resmi (manifest sudah dipatok ke `v0.3.0-alpha.6`
  dan belum disubmit ke winget-pkgs); artefak macOS/Linux belum pernah dijalankan langsung di mesinnya.
- Intersep jaringan masih Windows/WebView2 saja; injeksi cosmetic berjalan setelah load (`PageLoadEvent::Finished`);
  `$redirect`/`$removeparam` belum diterapkan; `DownloadEngine` belum punya API hapus task (remove di UI masih UI-only).
- HTTPS-only belum menulis ulang klik link in-page (TabNav); reader mode styling bisa terpengaruh CSP halaman (`style-src`).

## [0.3.0-alpha.5] - 2026-12-27

Vertical tabs dan split view masuk ke shell desktop, plus 2 switch Settings dan 6 key Fluent baru.

### Added

- **Vertical tabs**: setting `tabs.vertical_tabs` (default `false`, `crates/fulgens-core/src/config.rs`; serde
  default agar `config.json` lama tetap termuat). Saat aktif, chrome WebView menjadi sidebar kiri full-height
  selebar 240 px (dibatasi 50% lebar window) dan content WebView pindah ke kanannya lewat
  `fn layout_rects(width, height, vertical_tabs) -> (Rect, Rect)` dan `App::relayout`. Command IPC baru
  `{ "cmd": "set_vertical_tabs", "enabled": bool }`; snapshot chrome memuat field `vertical_tabs`. Switch
  `#vertical-tabs-toggle` (`role="switch"`) di panel Settings dan aksi command palette
  (`palette_action_vertical_tabs`). Layout sidebar ada di `src/chrome/app.css` (`body.vertical-tabs`).
- **Split view**: setting `tabs.split_view` (default `false`; serde default untuk config lama). Tab aktif tampil
  di separuh kiri, tab berikutnya dalam urutan (wrap ke tab pertama) di separuh kanan dengan gap 1 px lewat
  `fn split_content_rects(content: Rect)` dan `fn split_pair(ids, active, split_view)`. Kalau tab kurang dari 2,
  tampilan kembali satu pane. Command IPC `{ "cmd": "set_split_view", "enabled": bool }`; snapshot chrome
  memuat field `split_view`. Switch `#split-view-toggle` di Settings dan aksi palette (`palette_action_split_view`).
  Saat panel overlay terbuka, kedua pane disembunyikan.
- **UI Settings & palette**: switch vertical tabs dan split view di panel Settings; command palette bertambah
  2 aksi (toggle vertical tabs, toggle split view).
- **i18n**: 6 key Fluent baru &mdash; `settings-vertical-tabs`, `settings-vertical-tabs-desc`, `settings-split-view`,
  `settings-split-view-desc`, `palette-action-vertical-tabs`, `palette-action-split-view` &mdash; di
  `locales/en/main.txt` dan `locales/id/main.txt`.
- **Tes baru**: `layout_rects_switches_between_top_bar_and_left_sidebar`,
  `split_content_rects_divides_content_with_a_one_pixel_gap`, `split_pair_selects_next_tab_and_wraps_around`,
  `chrome_commands_parse_vertical_tabs_and_split_view`, `snapshot_exposes_vertical_tabs_and_split_view_flags`
  (root, `fulgens` 33 &rarr; 38), dan `layout_flags_default_off_for_older_configs` (`fulgens-core` 16 &rarr; 17).
  Total tes workspace: `fulgens` 38, `fulgens-core` 17, `fulgens-download` 32 + 2 doctest, `fulgens-shields`
  21 + 1 doctest; `fmt`, `clippy -D warnings`, `node --check` bersih.

### Changed

- Versi dinaikkan ke `0.3.0-alpha.5`.
- Command palette bertambah dari 21 ke 23 aksi; i18n naik dari 117 ke 123 key Fluent di `locales/en/main.txt`
  dan `locales/id/main.txt` (`I18N_KEYS` panjang 123).
- Helper `save_config` dipakai ulang untuk menyimpan `set_vertical_tabs` dan `set_split_view`.

### CI & distribusi

- Sejak commit `7ff4743`, release workflow menerbitkan GitHub Release sebagai rilis normal (bukan prerelease)
  agar tampil di sidebar repo; label alpha/beta tetap di tag dan judul.
- **CI (`.github/workflows/ci.yml`)**: hijau di Ubuntu, Windows, dan macOS untuk commit `7972e20` &mdash; run
  `52071603812` (branch `main`) dan run `52071607496` (tag `v0.3.0-alpha.5`).
- **Release (`.github/workflows/release.yml`)**: run `52071607489` sukses dan otomatis menerbitkan rilis
  `v0.3.0-alpha.5` sebagai rilis normal (`prerelease=false`) dengan 10 aset hasil build CI: ZIP Windows x64
  (`fulgens-0.3.0-alpha.5-windows-x64.zip`, sha256
  `59aab5f515c110aaf14c64173a52284db28be1d903074332993a603ddf83dc96`), DMG macOS universal, tar.gz + `.deb`
  Linux, SBOM CycloneDX, `SHA256SUMS`, dan file `.sha256` pendamping.
- **Winget**: manifest di `packaging/windows/winget/` dipatok ke `0.3.0-alpha.5`; `InstallerSha256` diisi dari
  aset `fulgens-0.3.0-alpha.5-windows-x64.zip.sha256`
  (`59aab5f515c110aaf14c64173a52284db28be1d903074332993a603ddf83dc96`). Belum disubmit ke winget-pkgs.

### Known gaps

- CSS sidebar vertical tabs dan pane split view belum dites visual di WebView sungguhan; unit test baru
  memverifikasi geometri (`layout_rects`, `split_content_rects`, `split_pair`).
- Companion split view bersifat posisional: tab berikutnya dalam urutan `App::tabs` (termasuk tab live/sleeping),
  bukan pilihan per-tab; panel overlay menyembunyikan kedua pane.
- Masih belum: tab groups/workspaces, screenshot, history SQLite FTS, auto-update bertanda tangan (Ed25519),
  signing/notarization, aplikasi Android/iOS, rilis winget resmi (manifest masih dipatok ke `v0.3.0-alpha.5`
  dan belum disubmit ke winget-pkgs); artefak macOS/Linux belum pernah dijalankan langsung di mesinnya.
- Intersep jaringan masih Windows/WebView2 saja; injeksi cosmetic berjalan setelah load (`PageLoadEvent::Finished`);
  `$redirect`/`$removeparam` belum diterapkan; `DownloadEngine` belum punya API hapus task.
- HTTPS-only belum menulis ulang klik link in-page (TabNav).

## [0.3.0-alpha.4] - 2026-12-27

Mode HTTPS-only dan reader mode tersambung ke shell desktop, plus 4 key Fluent baru.

### Added

- **HTTPS-only mode**: config `privacy.https_only` (sudah ada di `fulgens-core`, default `true`) sekarang
  ditegakkan di `src/main.rs` lewat `fn apply_https_only(url: &str, enabled: bool) -> String`. Fungsi ini
  hanya meng-upgrade URL `http://` ke `https://`; URL `https://`, `fulgens://`, `about:`, `file:`, dan query
  pencarian dibiarkan apa adanya. Dipanggil di `App::navigate` (setelah `resolve_input`) dan di awal
  `App::create_tab`. Command IPC baru `{ "cmd": "set_https_only", "enabled": bool }`; `App` menyimpan
  nilainya ke config dan mengeksposnya di `Snapshot.https_only`.
- **Toggle HTTPS-only di Settings**: switch native `#https-only-toggle` (`role="switch"`) di kartu privacy
  panel `#panel-settings`, label/deskripsi dipulihkan dari snapshot; state JS `state.httpsOnly` default `true`.
- **Reader mode**: command IPC `{ "cmd": "reader_mode" }`; `fn reader_mode_script() -> String` disuntik ke
  tab aktif lewat `webview.evaluate_script`. Overlay `#__fulgens_reader` + `<style id="__fulgens_reader_style">`
  yang bisa di-toggle: memilih `article`/`main`/`body`, meng-clone lalu membuang `script`, `style`, `nav`,
  `aside`, `footer`, `header`, `form`, `iframe`, `svg`, `button`, `canvas`, `video`, `audio` serta atribut
  `on*` dan `javascript:`; kolom baca 680 px terpusat (18 px/1.7, teks `#f7f4ee` di latar `#1c1c1c`), judul +
  tombol Exit, `Esc` menutup overlay dan memulihkan overflow; seluruhnya dibungkus `try/catch`.
- **UI reader mode**: tombol ikon toolbar `#reader-button` (ikon buku terbuka) dan aksi command palette
  `palette_action_reader`.
- **i18n**: 4 key Fluent baru &mdash; `settings-https-only`, `settings-https-only-desc`, `reader-mode`,
  `palette-action-reader` &mdash; di `locales/en/main.txt` dan `locales/id/main.txt`.
- **Tes baru (root)**: `apply_https_only_upgrades_http_urls_only_when_enabled`,
  `reader_mode_script_toggles_a_scoped_reader_overlay`, `chrome_commands_parse_https_only_and_reader_mode`,
  `snapshot_exposes_https_only_flag`. Total tes workspace: `fulgens` 33 (dari 29), `fulgens-core` 16,
  `fulgens-download` 32 + 2 doctest, `fulgens-shields` 21 + 1 doctest; `fmt`, `clippy -D warnings`,
  `node --check` bersih.

### Changed

- Versi dinaikkan ke `0.3.0-alpha.4`.
- Snapshot chrome mendapat field `https_only`; command palette bertambah satu aksi (reader mode) menjadi 21 aksi.
- i18n naik dari 113 ke 117 key Fluent di `locales/en/main.txt` dan `locales/id/main.txt` (`I18N_KEYS`
  panjang 117).

### CI & distribusi

- **CI (`.github/workflows/ci.yml`)**: hijau di Ubuntu, Windows, dan macOS untuk commit `1b211c4` &mdash; run
  `52068369768` (branch `main`) dan run `52068374613` (tag `v0.3.0-alpha.4`).
- **Release (`.github/workflows/release.yml`)**: run `52068374534` sukses dan otomatis menerbitkan rilis
  `v0.3.0-alpha.4` (prerelease) dengan aset hasil build CI: ZIP Windows x64, DMG macOS universal, tar.gz +
  `.deb` Linux, SBOM CycloneDX, `SHA256SUMS`, dan file `.sha256` pendamping.
- **Winget**: manifest di `packaging/windows/winget/` dipatok ke `0.3.0-alpha.4`; `InstallerSha256` diisi dari
  aset `fulgens-0.3.0-alpha.4-windows-x64.zip.sha256`
  (`a21e00d97e13236f2022a666312d506b9fb14bab359de35d973b22994b2a7077`). Belum disubmit ke winget-pkgs.

### Known gaps

- Mode HTTPS-only belum menulis ulang klik link in-page yang dilaporkan lewat TabNav; hanya jalur resolver
  (`App::navigate` / `App::create_tab`) yang di-upgrade.
- Gaya reader mode memakai `<style>` inline yang bisa diblokir CSP halaman ketat (`style-src`); overlay tetap
  terpasang tetapi styling bisa terdegradasi.
- Masih belum: vertical tabs/tab groups/workspaces/split view, screenshot, SQLite FTS, auto-update bertanda
  tangan (Ed25519), aplikasi Android/iOS, signing/notarization, dan rilis winget resmi (manifest sudah dipatok
  ke `v0.3.0-alpha.4` tetapi belum disubmit ke winget-pkgs); artefak macOS/Linux belum pernah dijalankan
  langsung di mesinnya.
- Intersep jaringan masih Windows/WebView2 saja; injeksi cosmetic berjalan setelah load (`PageLoadEvent::Finished`);
  `$redirect`/`$removeparam` belum diterapkan.
- `DownloadEngine` masih belum punya API hapus task; tombol remove di panel Downloads hanya menyembunyikan entri.

## [0.3.0-alpha.3] - 2026-12-27

Chrome jadi jauh lebih bisa dipakai (command palette, saran omnibox, find-in-page, buka lagi tab tertutup,
chrome responsif sampai 480 px), plus CI dan pipeline paket desktop 3 OS.

### Added

- **Command palette** (`Ctrl/Cmd+K`): 20 aksi (tab, navigasi, shield, panel, tema, zoom, print, DevTools,
  hapus data, dll.) + tab yang terbuka + halaman dari bookmarks/history, bisa dicari dan dinavigasi keyboard.
- **Saran omnibox**: dari history dan bookmarks, keyboard-navigable, tampil sebagai shelf di dalam bar chrome
  81 px karena WebView halaman mulai di bawah bar.
- **Find-in-page bar** (`Ctrl/Cmd+F`): memakai `window.find` lewat command `{ "cmd": "find_in_page" }`,
  dengan navigasi maju/mundur dan pencarian berikutnya.
- **Reopen closed tab** (`Ctrl/Cmd+Shift+T`): stack in-memory newest-first, dibatasi 25 entri; snapshot chrome
  mengirim field `closed`.
- **Download row "Copy URL"**: tombol menyalin URL download langsung dari baris di panel Downloads.
- **Shortcut keyboard**: yang lama dipertahankan, ditambah `Ctrl/Cmd+D` (bookmark), `Ctrl/Cmd+Shift+Z`
  (tidurkan tab), dan aksi lain di command palette.
- **Chrome responsif**: aturan kompak di &le;720 px, &le;520 px, dan &le;480 px; semua kontrol tetap
  terjangkau dan tidak ada tombol toolbar yang disembunyikan.
- **Tes baru (root)**: `push_closed_tab`, `find_in_page_script`, parsing command, dan `I18N_KEYS`. Total tes
  workspace: `fulgens` 29, `fulgens-core` 16, `fulgens-download` 32 + 2 doctest, `fulgens-shields` 21 + 1 doctest.
- **`scripts/make-icns.py`**: generator `assets/fulgens.icns` (stdlib) dari PNG yang sudah ada.

### Changed

- Versi dinaikkan ke `0.3.0-alpha.3`.
- `MIN_WIDTH` diturunkan: 720 &rarr; 480 px.
- IPC command baru: `reopen_tab` dan `find_in_page { text, forward }` (`forward` default `true`); snapshot
  chrome mendapat field `closed`.
- i18n naik dari 81 ke 113 key Fluent di `locales/en/main.txt` dan `locales/id/main.txt`.

### CI & distribusi

- **`.github/workflows/ci.yml`**: matrix Ubuntu/Windows/macOS &mdash; `cargo fmt --check`,
  `clippy -D warnings`, `test`, dan build release.
- **`.github/workflows/release.yml`**: dipicu tag `v*` (juga manual); build ZIP Windows flat + `WebView2Loader.dll`,
  macOS universal `Fulgens.app` + DMG, Linux `.tar.gz` + `.deb`, SBOM CycloneDX best-effort, `SHA256SUMS`, dan
  GitHub Release dengan flag prerelease otomatis untuk `-alpha`/`-beta`/`-rc`.
- **`packaging/windows/`**: `package.py`, `install.ps1`/`uninstall.ps1` per-user, `fulgens.iss` (Inno Setup),
  `AppxManifest.xml` (template MSIX), dan `winget/` (3 manifest, hash masih placeholder).
- **`packaging/macos/`**: `Info.plist`, `entitlements.plist`, `build-app.sh`, `build-dmg.sh`.
- **`packaging/linux/`**: `fulgens.desktop`, `build-tar.sh`, `build-deb.sh`, template Flatpak
  `flatpak/org.giggs1909.Fulgens.yml`.
- **`packaging/README.md`** dan `assets/fulgens.icns` (dibuat `scripts/make-icns.py`).
- Windows terverifikasi lokal (packaging zip, install/uninstall per-user); skrip CI macOS/Linux masih template dan
  belum diverifikasi di host Windows.

### Known gaps

- Belum ada shell/paket native Android atau iOS (tidak ada `android/`/`ios/`, release workflow tanpa job mobile).
- Signing/notarization desktop belum dilakukan; build dev tidak ditandatangani dan belum ada distribusi resmi
  (MSIX, Flatpak, AppImage, winget dengan hash asli).
- Skrip build macOS/Linux di CI belum diverifikasi lokal; hanya Windows yang ter-build dan terverifikasi di host ini.
- Vertical tabs, tab groups, workspaces, split view, reader mode, screenshot, dan toggle HTTPS-only belum ada.
- Auto-update bertanda tangan (Ed25519) dan history SQLite FTS belum ada; history masih di `library.json` dengan
  batas 200 entri.
- Intersep jaringan masih Windows/WebView2 saja; injeksi cosmetic berjalan setelah load (`PageLoadEvent::Finished`);
  `$redirect`/`$removeparam` belum diterapkan.
- `DownloadEngine` masih belum punya API hapus task; tombol remove di panel Downloads hanya menyembunyikan entri.

## [0.3.0-alpha.2] - 2026-12-27

Intersep request jaringan WebView2 dan injeksi cosmetic filter sekarang tersambung ke runtime Shields.

### Added

- **Intersep request jaringan (Windows/WebView2)**: tiap tab WebView mendaftarkan handler `WebResourceRequested`
  (filter `*`, semua resource context) lewat `WebViewExtWindows::webview()` / `environment()` dan `webview2-com` 0.39.
  Request `http(s)` dicek ke `ShieldsRuntime::check_request(url, page_url, request_type, method)` dengan level
  efektif per-situs; yang diblokir dijawab `403 Forbidden` kosong. Resource context WebView2 dipetakan ke tipe
  request: document&rarr;`document`, stylesheet&rarr;`stylesheet`, image&rarr;`image`, media&rarr;`media`,
  font&rarr;`font`, script&rarr;`script`, XHR/fetch/EventSource&rarr;`xhr`, websocket&rarr;`websocket`, ping&rarr;`ping`,
  CSP report&rarr;`csp_report`, sisanya&rarr;`other`. URL internal `fulgens://` (`http(s)://fulgens.*`) dilewati.
  URL halaman tab dilacak dari event navigasi dan dibagikan ke handler. Counter blocked naik di
  `ShieldsRuntime::check_request`; selama panel Shields terbuka, snapshot di-refresh live (throttle ~250 ms).
- **Injeksi cosmetic filter (semua platform)**: saat `PageLoadEvent::Finished`, untuk halaman `http(s)` shell
  mengambil `ShieldsRuntime::cosmetic_resources(page_url)` lalu menyuntik lewat `evaluate_script`:
  `<style id="__fulgens_cosmetic">` berisi satu rule `selector { display: none !important; }` per hide selector,
  plus scriptlet yang dibungkus `try{...}catch(e){}`. Jumlah cosmetic hide dicatat runtime.
- **Shields runtime bersama**: `Arc<Mutex<ShieldsRuntime>>` dipakai bersama oleh app shell dan handler request tab;
  saat refresh background mengganti runtime dengan yang baru, request berikutnya langsung memakai daftar/policy baru.
- **Tes baru**: pemetaan resource context ke tipe request dan builder script cosmetic.
- **Dependency baru (Windows-only)**: `webview2-com = "0.39"`, `windows = "0.62"` (fitur `Win32_System_Com`).

### Changed

- Versi dinaikkan ke `0.3.0-alpha.2`.

### Known gaps

- Intersep request jaringan baru jalan di Windows (WebView2); content-rule list WKWebView (macOS/iOS) dan
  intersep WebKitGTK (Linux) belum tersambung.
- Injeksi cosmetic berjalan setelah halaman selesai dimuat (`PageLoadEvent::Finished`), belum di document-start /
  sebelum paint pertama; CSP halaman bisa memengaruhi injeksi `<style>` inline.
- Request dokumen (termasuk iframe document yang dilaporkan WebView2) dipetakan ke `document`, jadi exempt
  `document` di level Standard ikut berlaku untuknya. Keputusan `$redirect` / `$removeparam`
  (`ShieldDecision.redirect` / `rewritten_url`) belum diterapkan &mdash; baru blocking.
- `DownloadEngine` masih belum punya API hapus task; tombol remove di panel Downloads hanya menyembunyikan entri.
- Build Windows memakai toolchain GNU dan butuh `WebView2Loader.dll` di samping `fulgens.exe` (disertakan di ZIP release).
- Signing/notarization, auto-update, MSIX/AAB/IPA, dan paket Android/iOS belum ada.

## [0.3.0-alpha.1] - 2026-12-27

Rilis alpha pertama yang bisa dipakai: shell desktop, Shields runtime, TurboDL, dan panel chrome lengkap.

### Added

- **Shell desktop** (`src/main.rs`): window `tao` + chrome `wry`/`WebView` + satu child WebView per tab,
  restore sesi dari `session.json`, omnibox (URL, pencarian DuckDuckGo, skema internal `fulgens://`),
  tab baru/tutup/pindah, back/forward/reload, 3 tema (Dark/Light/AMOLED) yang disimpan ke config.
- **Panel chrome** (`src/chrome/`): overlay full-window untuk **Shields**, **Downloads**, **Library**
  (bookmarks + history, persist ke `library.json`), dan **Settings** (tema, zoom 50&ndash;300%, print,
  DevTools, tidurkan tab, tutup tab, clear browsing data).
- **Shields runtime** (`crates/fulgens-shields/src/runtime.rs`): `ShieldsRuntime` di atas `adblock-rust`
  dengan EasyList + EasyPrivacy (uBO/AdGuard opsional), cache daftar di disk, refresh HTTP kondisional di
  thread background, policy level per-situs (off/relaxed/standard/strict) di `shields/policy.json`, dan
  statistik runtime (blocked, lists, last updated).
- **TurboDL** (`crates/fulgens-download/src/engine.rs`): `DownloadEngine` dengan unduhan multi-koneksi
  HTTP Range, resume dari file `.part`, retry, journal state di `<data>/turbo-dl`, output ke
  `<data>/downloads`, dan ticker UI 600 ms untuk progres.
- **i18n**: 81 key Fluent untuk `en` dan `id`; snapshot chrome mengirim `strings`, dan `i18n.json`
  tersedia di protokol internal.
- **Brand**: ikon red panda transparan (16&ndash;512 PNG, ICO, SVG).
- **Docs**: README status alpha, catatan arsitektur di `docs/`.

### Changed

- Proyek di-rename menjadi **Fulgens** (crate, paket, data dir `%APPDATA%\Fulgens`, env
  `FULGENS_DATA_DIR`, protokol `fulgens`, README, docs, aset).
- Locale Fluent dipindah ke `locales/{en,id}/main.txt` agar tidak muncul di statistik bahasa GitHub.

### Known gaps

- Intersep request jaringan di level WebView belum tersambung ke `ShieldsRuntime::check_request`; panel
  Shields saat ini menampilkan statistik runtime dan mengatur level per-situs.
- Injeksi cosmetic (`cosmetic_css` / script) belum dipasang ke halaman.
- `DownloadEngine` belum punya API hapus task; tombol remove di panel hanya menyembunyikan entri.
- Build Windows memakai toolchain GNU dan butuh `WebView2Loader.dll` di samping `fulgens.exe`.
- Signing, notarization, auto-update, dan paket Android/iOS belum ada.

[0.3.0-alpha.7]: https://github.com/Giggs1909/fulgens/releases/tag/v0.3.0-alpha.7
[0.3.0-alpha.6]: https://github.com/Giggs1909/fulgens/releases/tag/v0.3.0-alpha.6
[0.3.0-alpha.5]: https://github.com/Giggs1909/fulgens/releases/tag/v0.3.0-alpha.5
[0.3.0-alpha.4]: https://github.com/Giggs1909/fulgens/releases/tag/v0.3.0-alpha.4
[0.3.0-alpha.3]: https://github.com/Giggs1909/fulgens/releases/tag/v0.3.0-alpha.3
[0.3.0-alpha.2]: https://github.com/Giggs1909/fulgens/releases/tag/v0.3.0-alpha.2
[0.3.0-alpha.1]: https://github.com/Giggs1909/fulgens/releases/tag/v0.3.0-alpha.1
