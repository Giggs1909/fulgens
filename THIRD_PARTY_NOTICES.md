# Third-Party Notices — Ailurus

Ailurus adalah proyek greenfield (dibangun dari nol) yang dilisensikan di bawah **Mozilla Public
License 2.0** (lihat `LICENSE`). Dokumen ini mendata komponen pihak ketiga yang direncanakan/dipakai,
lisensi, dan atribusinya. Daftar final dan teks lisensi lengkap akan dihasilkan otomatis
(`cargo about`/`cargo deny`) pada setiap rilis.

## Dependencies utama (rencana)

| Komponen | Pemilik | Lisensi | Versi target | Peran |
| --- | --- | --- | --- | --- |
| `adblock` (`brave/adblock-rust`) | Brave Software | MPL-2.0 | 0.14.0 | Engine Shields |
| `wry` | Tauri Apps | MIT OR Apache-2.0 | 0.58.2+ | WebView wrapper |
| `tao` | Tauri Apps | Apache-2.0 OR MIT | 0.38.0 | Window/event loop |
| `serde`, `serde_json` | Serde contributors | MIT OR Apache-2.0 | 1.x | Serialisasi |
| `tokio` | Tokio contributors | MIT | 1.x | Async runtime |
| `reqwest` | Sean McArthur | MIT OR Apache-2.0 | 0.12.x | HTTP client |
| `rusqlite` | Rusqlite contributors | MIT | 0.32.x | SQLite store (history/bookmarks) |
| `sha2` | RustCrypto | MIT OR Apache-2.0 | 0.10.x | Checksum |
| `fluent`, `fluent-bundle`, `unic-langid` | Project Fluent | Apache-2.0 OR MIT | 0.16.x | i18n |
| `ed25519-dalek` | dalek cryptography | BSD-3-Clause | 2.x | Tanda tangan manifest update |
| `sanitize-filename` | Sanity/kiduyan | MIT | 0.5.x | Sanitasi nama file |
| `url` | Servo contributors | MIT OR Apache-2.0 | 2.5.x | URL parsing |
| `base64` | Alice Ryhl | MIT OR Apache-2.0 | 0.23.x | Encoding |

## Platform-specific

| Komponen | Lisensi | Catatan |
| --- | --- | --- |
| `webview2-com`, `windows` crates | MIT OR Apache-2.0 | Windows WebView2 integration |
| WebView2 Runtime | Proprietary (Microsoft, redistribusi gratis) | Milik OS/terpasang di Windows 10/11 |
| WKWebView / WebKit | BSD-3-Clause / LGPL-2.1 | Bagian dari macOS/iOS |
| WebKitGTK | LGPL-2.1+ | Linux |
| Android WebView | Proprietary (Google/OS) | Android |

## Daftar filter (diunduh runtime, TIDAK dibundel)

| Sumber | Lisensi per upstream | Catatan |
| --- | --- | --- |
| EasyList | GPLv3 / CC BY-SA 3.0 (dual) | Atribusi ditampilkan di Settings &rarr; Shields |
| EasyPrivacy | GPLv3 / CC BY-SA 3.0 (dual) | idem |
| uBlock Origin filter lists | GPLv3 | idem |
| Brave filter lists | MPL-2.0 | idem (cek per file sebelum jadi default) |

## Inspirasi desain (tidak ada kode yang disalin)

Brave, Chromium/Chrome, Microsoft Edge, Mozilla Firefox, Tor Browser, Vivaldi, Arc, Zen, Safari,
Internet Download Manager, Free Download Manager, Gopeed (GPL-3.0 &mdash; ide saja), aria2 (GPL-2.0 &mdash; ide saja),
Motrix (MIT &mdash; ide saja). Fitur yang diinspirasi disebut di `docs/FEATURES.md` dan `docs/SOURCES.md`.

## Atribusi wajib

- **Mozilla Public License 2.0** &mdash; teks lengkap di `LICENSE` (sumber: mozilla.org/MPL/2.0).
- **adblock-rust** &mdash; Brave Software, MPL-2.0, https://github.com/brave/adblock-rust.
- **Tauri Apps (wry, tao)** &mdash; MIT/Apache-2.0, https://github.com/tauri-apps.
- **Project Fluent** &mdash; Apache-2.0/MIT, https://projectfluent.org.

## Catatan kepatuhan

- Semua dependency Rust akan diverifikasi dengan `cargo deny` terhadap daftar lisensi yang diizinkan
  (MPL-2.0, MIT, Apache-2.0, BSD-2/3, ISC, Unicode-3.0, Zlib, CC0).
- Lisensi copyleft kuat (GPL/AGPL) tidak boleh masuk dependency; hanya dipakai sebagai referensi bacaan.
- Setiap rilis menyertakan `SBOM` CycloneDX dan `SHA256SUMS`.
