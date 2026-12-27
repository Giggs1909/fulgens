# Distribusi & Signing Resmi — Fulgens

> Permintaan "instalasi bypass supaya tidak repot memindai" **tidak bisa dan tidak akan** dilakukan
> lewat bypass keamanan (SMARTSCREEN, Gatekeeper, Play Protect, App Review). Yang legit adalah
> **jalur resmi**: paket ditandatangani, tercatat, dan masuk store/registry. Dokumen ini menuliskan
> jalur itu langkah demi langkah + estimasi biaya.

## 1. Build matrix universal

| OS | Arsitektur | Format utama | Sumber install resmi |
| --- | --- | --- | --- |
| Windows | x64, ARM64 | MSIX, EXE setup, ZIP portable | Microsoft Store, GitHub Releases (Authenticode), winget |
| macOS | universal (x64 + arm64) | DMG, PKG, ZIP | Developer ID (notarized) di GitHub Releases; opsional Mac App Store |
| Linux | x64, ARM64 | Flatpak, Snap, deb, rpm, AppImage | Flathub, Snap Store, repo APT/RPM, GitHub Releases |
| Android | arm64-v8a, armeabi-v7a, x86_64 | AAB (Play), APK | Google Play (Play App Signing), GitHub Releases, opsional F-Droid |
| iOS | arm64 | IPA (App Store / TestFlight) | Apple App Store, TestFlight (WebKit only) |

Semua build berasal dari satu repo greenfield dengan CI matrix: fmt, clippy, test, build 6 desktop lane
+ Android + iOS.

## 2. Jalur signing resmi per OS

### Windows
1. **Microsoft Store (MSIX)** &mdash; paling murah: Microsoft me-re-sign paket, update via Store, listing resmi.
   Biaya: gratis (akun Partner Center; biaya satu kali mungkin ada, cek kebijakan terbaru).
2. **Di luar Store** &mdash; butuh Authenticode:
   - **Azure Artifact Signing** (formerly Trusted Signing): ~$9.99/bulan, tersedia untuk individu/organisasi
     di US/CA/EU/UK (cek kelayakan negara). Sertifikat jangka pendek, integrasi CI.
   - **OV certificate**: ~$150&ndash;300/tahun, key di HSM/token cloud.
   - **EV**: lebih mahal; EV **tidak lagi** otomatis melewati SmartScreen (sejak 2024), tapi membantu reputasi.
   - Self-signed: hanya untuk development, akan memicu peringatan.
3. **SmartScreen reputation**: dibangun dari waktu, signing konsisten, volume download, dan tidak ada laporan malware.
   Tidak ada tombol "hilangkan peringatan ini"; hanya jalur Store atau reputation.
4. **winget**: submit manifest ke `microsoft/winget-pkgs` setelah installer ada + hash SHA-256.

### macOS
1. **Developer ID** + **notarization**: butuh Apple Developer Program ($99/tahun).
   - `codesign --deep --force --options runtime --sign "Developer ID Application: ..."`
   - `xcrun notarytool submit Fulgens.dmg --keychain-profile ... --wait`
   - `xcrun stapler staple Fulgens.dmg`
   - Verifikasi: `spctl -a -vvv -t install Fulgens.dmg` &rarr; accepted.
2. **Mac App Store** (opsional): sandbox wajib (entitlements), packaging Xcode, update hanya via MAS,
   review Apple. Cocok sebagai kanal kedua.
3. Hardened Runtime + entitlements minimal; tidak ada disable-library-validation kecuali perlu.

### iOS
- Aturan **App Store Review Guideline 2.5.6**: apps yang menjelajah web wajib memakai **WebKit** dan
  WebKit JavaScript &mdash; kecuali **entitlement engine alternatif** (EU, iOS 17.4+/iPadOS 18+) dengan syarat
  berat: WebAssembly/WPT &ge; 90%, Test262 &ge; 80%, engine dalam bahasa memory-safe, distribusi hanya EU,
  update keamanan mengikuti rilis engine (<= 15 hari), plus syarat bisnis lain. Belum diverifikasi untuk Jepang.
- Rencana v1: **WKWebView + WKContentRuleList** (Shields) + TurboDL native; submit via TestFlight lalu App Store.
- Siapkan privacy nutrition label ("Data Not Collected"), tidak ada tracking iklan.

### Android
- **AAB wajib** untuk Play. **Play App Signing** (Google memegang app signing key; upload key di CI).
- Target API:
  - Mulai **31 Agustus 2026**: aplikasi baru dan update wajib target **API 36+**.
  - Aplikasi lama harus minimal target API 35 untuk tetap tersedia di perangkat baru (perpanjangan sampai 1 Nov 2026).
  - Cek Play Console saat rilis untuk aturan terbaru.
- Tidak ada pembatasan engine seperti iOS; WebView/GeckoView bebas (kebijakan detail cek ulang).
- Wajib: privacy policy URL, Data Safety form, iklan/target audience (tidak ada iklan), content rating.
- Opsional: F-Droid (butuh reproducible build, tanpa proprietary blobs; WebView dari OS = aman).
- APK langsung di GitHub Releases untuk sideload yang sadar risiko.

### Linux
- **Flatpak** via Flathub (rekomen): manifest, runtime (mis. `org.freedesktop.Platform`), akses filesystem
  terbatas; WebKitGTK dari runtime.
- **Snap** (Snap Store), **deb/rpm** via repo APT/DNF (signing GPG repo) atau GitHub Releases.
- **AppImage**: tanpa store signing (kepercayaan dari checksum + TLS situs rilis).
- AUR untuk Arch.

## 3. Kenapa "bypass scan" tidak dilakukan

- Windows SmartScreen/Gatekeeper/Play Protect adalah kontrol keamanan pengguna. Membypass-nya (mis. trik
  unsigned, packer, rename) tidak membuat installer lebih aman &mdash; malah melatih pengguna percaya pada
  binary tak terverifikasi.
- Satu-satunya cara supaya install "tidak repot memindai": **distribusi lewat store resmi** atau
  **tanda tangan terverifikasi + reputasi**. Itu yang direncanakan.
- Untuk test internal/RC: unsigned dev build boleh, diberi label "DEV BUILD &mdash; not for public".

## 4. Auto-update

- Manifest `manifest-<channel>.json` ditandatangani **Ed25519** (public key embed di binary).
- Desktop:
  - Windows: MSIX update via Store; EXE via updater sendiri (download installer terverifikasi, jalankan senyap).
  - macOS: Sparkle 2 dengan EdDSA key (gratis, mature).
  - Linux: serahkan ke package manager untuk Flatpak/Snap/deb/rpm; AppImage pakai updater integrasi.
- Mobile: Play/App Store/TestFlight.
- Signature diverifikasi SEBELUM eksekusi; rollback/version pinning tersedia; channel stable/beta.

## 5. Supply chain

- `cargo audit`, `cargo deny` (lisensi + advisory) di CI; Dependabot/Renovate.
- SBOM CycloneDX tiap rilis (`cargo cyclonedx` / `syft`).
- Build reproducible bila memungkinkan (pin toolchain via `rust-toolchain.toml`, lockfile, no network-dependent build).
- Secrets signing hanya di CI secret, tidak pernah di repo.
- Checksum SHA-256 semua aset rilis + ditandatangani (minisign/Ed25519).

## 6. Biaya estimasi

| Item | Perkiraan biaya | Wajib? |
| --- | --- | --- |
| Microsoft Partner Center (Store) | ~$0&ndash;19 sekali (cek kebijakan) | Disarankan |
| Azure Artifact Signing | ~$9.99/bulan | Disarankan jika di luar Store |
| OV code signing cert | ~$150&ndash;300/tahun | Alternatif |
| Apple Developer Program | $99/tahun | Wajib untuk macOS notarized + iOS |
| Google Play Console | $25 sekali | Wajib untuk Play |
| Domain/privacy policy | ~$10/tahun | Disarankan |
| Flathub/Snap/AUR/winget | gratis | Opsional |

## 7. Release checklist

- [ ] Semua test + audit lolos; versi di `Cargo.toml`/`CHANGELOG.md` sinkron.
- [ ] Build semua lane (Win x64/ARM64, mac universal, Linux x64/ARM64, Android AAB/APK, iOS IPA).
- [ ] Sign: signtool/codesign+notarize/Play upload key (AAB ditandatangani CI).
- [ ] Verifikasi: `signtool verify /pa`, `spctl -a -vvv`, `notarytool log` bersih, APK/AAB `apksigner verify`.
- [ ] SBOM + SHA256SUMS + tanda tangan manifest update.
- [ ] GitHub Release (notes, aset, checksum) di channel yang benar.
- [ ] Submit winget/Flathub/Snap/Play/App Store (bila rilis stable).
- [ ] Smoke test install di VM bersih tiap OS.
- [ ] Umumkan; pantau crash report opt-in 48 jam.
