# UI/UX — Fulgens Design Language

> Tujuan: chrome yang **hidup tapi tenang** &mdash; magnetic, responsif, aksesibel, dan jelas bukan
> hasil template AI. Satu aksen besar, sisanya netral. Tidak ada dekorasi tanpa fungsi.

## 1. Identitas & rasa

- Nama: **Fulgens** (red panda). Maskot: wajah red panda realistis (lihat `assets/fulgens-512.png`) &mdash;
  cute untuk ikon, serius untuk UI.
- Rasa: **Calm precision + playful warmth**. Apple-like polish (spacing, tipografi) + Brave-like privacy
  confidence + Arc/Linearity-style sidebar focus. Bukan "cyberpunk neon", bukan "AI gradient".
- Satu aksen: **Fur Orange**. Warna lain hanya semantik (success/warning/danger).

## 2. Token warna

### Core (dark default)
| Token | Nilai | Pakai |
| --- | --- | --- |
| `bg/base` | `#0B0D10` | background utama (Obsidian) |
| `bg/sunken` | `#08090B` | area di bawah chrome / well |
| `surface/1` | `#14181F` | panel, popover, sidebar (Graphite) |
| `surface/2` | `#1B2029` | hover, input, card |
| `surface/3` | `#242B36` | pressed, selected subtle |
| `border/subtle` | `rgba(255,255,255,.07)` | hairline 1px |
| `border/strong` | `rgba(255,255,255,.14)` | fokus, divider penting |
| `text/1` | `#F6EDE3` | teks utama (Cream) |
| `text/2` | `#B6B3AD` | teks sekunder |
| `text/3` | `#7C7A76` | placeholder, disabled |
| `accent` | `#F26B2E` | Fur Orange (aksi utama, active tab indicator) |
| `accent/hover` | `#FF7F42` | hover |
| `accent/pressed` | `#C63D1A` | pressed (Ember) |
| `accent/soft` | `rgba(242,107,46,.14)` | background chip/selected |
| `maroon` | `#3A1512` | dekoratif brand, eye mask icon |
| `success` | `#3FB68B` | aman / tersimpan |
| `warning` | `#E9B949` | peringatan |
| `danger` | `#E5484D` | error / block |

### Light theme
`bg/base #FAF7F2`, `surface/1 #FFFFFF`, `surface/2 #F3EEE7`, `border/subtle rgba(20,16,12,.08)`,
`text/1 #1A1614`, `text/2 #5D5750`, accent tetap `#D9541C` (sedikit lebih gelap agar AA).

### AMOLED
`bg/base #000000`, `surface/1 #0A0B0D`, `surface/2 #121418`, border hairline lebih redup.
Accent tetap `#F26B2E`.

Aturan: rasio kontras teks utama &ge; 7:1, teks sekunder &ge; 4.5:1. Fokus ring 2px `accent` + offset 2px.

## 3. Tipografi

- Stack: `"Segoe UI Variable", "SF Pro Text", Inter, system-ui, sans-serif` (UI);
  mono: `"Cascadia Code", "SF Mono", "JetBrains Mono", ui-monospace`.
- Skala: 11 (caption), 12 (meta), 13 (default UI), 14 (body), 16 (subtitle), 20 (title), 28 (page H1).
- Line-height 1.35 UI, 1.5 body. Tracking 0 di UI; -0.01em di heading besar.
- Angka **tabular-nums** untuk download speed/ETA/size, timer, statistik.
- Maksimal 2 weight (400, 600); 700 hanya untuk angka besar/hero.

## 4. Layout & grid

- Grid 4px (spacing: 4, 8, 12, 16, 24, 32, 48). Radius: 6 (kontrol kecil), 10 (popover/card),
  14 (dialog), 999 (pill). Jangan semua serba rounded-2xl.
- Desktop chrome default (horizontal): **tab strip 40 px + toolbar 41 px = 81 px**; bookmarks bar opsional 34 px.
- Mode vertikal: tab strip kiri 240 px (collapsible ke 48 px), toolbar tetap 41 px.
- Breakpoints: compact < 720 px (sembunyikan label toolbar, tab strip minimum), medium 720&ndash;1024,
  wide > 1024 (sidebar + split view nyaman).
- Mobile: toolbar bawah adaptif + FAB/aksi utama dalam jangkauan jempol (<= 44 px target); iOS ikut HIG,
  Android ikut Material 3 dengan warna brand.
- Tidak ada horizontal scroll di halaman built-in pada zoom 200%.

## 5. Motion & interaksi magnetik

Prinsip: **animasi hanya untuk menjelaskan perubahan state**, bukan pajangan. Semua animasi interruptible,
hanya `transform`/`opacity`, durasi 120&ndash;340 ms.

Token gerak:
| Token | Nilai | Pakai |
| --- | --- | --- |
| `motion/instant` | 0 ms | reduced motion / feedback instan |
| `motion/fast` | 140 ms, ease-out | hover, fokus, tooltip |
| `motion/frame` | 180 ms, cubic-bezier(.2,.8,.2,1) | buka/tutup tab, chip |
| `motion/spring` | stiffness 420, damping 34, mass 1 | reorder tab, sidebar expand |
| `motion/sheet` | 260 ms, spring damping 0.85 | command palette, popover besar |
| `motion/slow` | 340 ms | transisi halaman settings |
| `stagger` | 24 ms per item (maks 6 item) | daftar di command palette / empty state |

Komponen "magnetic":
1. **Tab strip**: tab yang di-drag sedikit "mengangkat" (`scale 1.02`, shadow 1 level, rotasi 0.5&deg;),
   slot target membuka ruang dengan spring; drop mengunci ke posisi dengan animasi 180 ms.
2. **Proximity glow**: tombol toolbar mendapat sorotan lembut mengikuti jarak kursor (radius 2&ndash;4 px),
   tanpa pulsing; hanya di pointer device.
3. **Edge snap**: menyentuh tepi window saat resize sidebar menjepit ke 240/48 px dengan magnet 12 px.
4. **Press feedback**: semua tombol turun 1 px + `scale(.98)` 90 ms saat ditekan.
5. **Popover origin**: panel muncul dari titik trigger (transform-origin), bukan dari tengah layar.
6. **Sidebar reveal**: tab vertikal baru muncul bertahap (stagger 24 ms), tab aktif punya indikator
   accent 2 px (bukan background penuh).
7. **New tab**: halaman start memakai reveal halus (opacity 0&rarr;1, 180 ms) &mdash; tanpa confetti.
8. **Download row**: progress bar licin (update 4 Hz), kecepatan angka tabular, selesai = centang halus.

`prefers-reduced-motion: reduce`: semua animasi spring/stagger diganti fade 120 ms atau instan;
proximity glow dimatikan; tetap ada feedback fokus dan state.

## 6. Komponen utama

- **Tab strip**: tab aktif dengan indikator accent bawah (2 px), judul truncated dengan fade kanan,
  favicon 16 px, close button hanya saat hover/aktif (selalu terlihat di touch), badge sleeping (bulan),
  audio indicator, pinned tab hanya favicon; tombol `+`; tab search (`Ctrl+Shift+A`).
- **Toolbar**: tombol back/forward/reload (ikon SVG 20 px stroke 1.75), omnibox pill (radius 10, bukan
  pill penuh) dengan security chip (gembok &rarr; peringatan HTTPS), zoom, bookmark star, shields badge
  dengan angka blocked tab ini, downloads indicator, menu (3 dot).
- **Omnibox**: saran dengan section (Search, Bookmarks, History, Bangs); highlight keyboard; enter
  langsung; paste-and-go jika teks mirip URL; tidak ada trending search dari server.
- **Shields popover**: header "Shields for <site>", toggle besar; breakdown (Ads, Trackers, Scripts,
  Frames, Cookies); total blocked; link "Manage lists"; tombol "Strict / Standard / Relaxed / Off".
- **Downloads (TurboDL)**: tab/panel; tiap baris: nama, ukuran, progress, speed (tabular), ETA, tombol
  pause/resume/cancel, menu "Open folder / Copy URL"; header: global speed, tombol "Paste URL".
- **Command palette (`Ctrl+K`)**: fuzzy search semua aksi; `>` aksi, `@` tab, `#` history, `?` bangs;
  preview singkat; Esc menutup; fokus kembali ke halaman.
- **Sidebar vertikal**: daftar tab dengan judul + domain, group collapsible, workspace switcher di atas.
- **Settings**: 2 kolom (kiri navigasi kategori, kanan konten), max width 880 px; search settings.
- **Halaman built-in**: start (logo kecil + search + shortcut tiles, tanpa news feed), history, bookmarks,
  downloads, shields stats, error page (`fulgens://error`), offline page.
- **Dialog/konfirmasi**: hanya untuk aksi destruktif; teks tombol spesifik ("Delete 3 downloads", bukan "OK").
- **Toast**: pojok kanan bawah, 4 s, satu aksi, tidak menumpuk lebih dari 2.

## 7. Copywriting

- Bahasa Indonesia dan Inggris setara; nada singkat, manusiawi, tanpa hype.
- Hindari: "Unleash the power of AI", "Revolutionary", "Seamlessly", "Oops!", emoji di label UI.
- Contoh: error network &rarr; "Can't reach this site. Check your connection or try again." +
  tombol "Try again" / "Details". Blocked download &rarr; "Download blocked: file type .exe from unknown source."
- Empty state: satu kalimat + satu aksi ("No downloads yet. Paste a link or start one from the web.").

## 8. Ikonografi

- Ikon SVG 20/24 px, stroke 1.75 px, sudut bulat, set custom minimal (satu keluarga), tanpa emoji.
- Ikon brand (red panda) hanya untuk logo app, ikon OS, halaman start kecil, dan halaman about.
- Status: warna + bentuk (jangan hanya warna) agar color-blind friendly.

## 9. Aksesibilitas (WCAG 2.2 AA)

- Semua kontrol reachable via keyboard, urutan fokus logis, focus-visible ring 2 px accent.
- ARIA benar untuk tablist/tab/tabpanel, dialog (focus trap + Esc), menu, progressbar (aria-valuenow),
  live region untuk status download selesai.
- Target klik minimal 24&times;24 CSS px (desktop), 44&times;44 (mobile).
- Zoom 200% dan reflow 320 px lebar tanpa kehilangan fungsi.
- Tidak mengandalkan warna saja; kontras memenuhi; `prefers-color-scheme` + override manual.
- Teks dapat dipilih di halaman built-in; tidak ada autoplay audio/video di halaman start.
- Reduced motion & reduced transparency dihormati.

## 10. Shortcut penting

| Aksi | Windows/Linux | macOS |
| --- | --- | --- |
| Tab baru / tutup | `Ctrl+T` / `Ctrl+W` | `Cmd+T` / `Cmd+W` |
| Reopen tab | `Ctrl+Shift+T` | `Cmd+Shift+T` |
| Command palette | `Ctrl+K` | `Cmd+K` |
| Pindah tab 1&ndash;8 / terakhir | `Ctrl+1..8` / `Ctrl+9` | `Cmd+1..8` / `Cmd+9` |
| Pindah tab berikut/sebelumnya | `Ctrl+Tab` / `Ctrl+Shift+Tab` | `Ctrl+Tab` / `Ctrl+Shift+Tab` |
| Tab search | `Ctrl+Shift+A` | `Cmd+Shift+A` |
| Find in page | `Ctrl+F` | `Cmd+F` |
| Download panel | `Ctrl+J` | `Cmd+J` |
| History | `Ctrl+H` | `Cmd+H` |
| Bookmark | `Ctrl+D` | `Cmd+D` |
| Reader mode | `Ctrl+Alt+R` | `Cmd+Option+R` |
| Screenshot | `Ctrl+Shift+S` | `Cmd+Shift+S` |
| Hard reload | `Ctrl+Shift+R` | `Cmd+Shift+R` |
| Zoom in/out/reset | `Ctrl+ +` / `Ctrl+ -` / `Ctrl+0` | `Cmd+ +` / `Cmd+ -` / `Cmd+0` |
| Sleep current tab | `Ctrl+Shift+Z` | `Cmd+Shift+Z` |

Semua shortcut bisa diubah di Settings &rarr; Shortcuts; tampilkan conflict warning.

## 11. Anti-AI-slop checklist (wajib lulus review)

- [ ] Tidak ada gradient ungu/biru neon "AI" di mana pun.
- [ ] Tidak ada glassmorphism di seluruh surface; blur hanya jika ada alasan (mis. window vibrancy opsional).
- [ ] Tidak ada emoji di UI/ikon fungsional.
- [ ] Tidak ada animasi dekoratif > 400 ms, pulsing loop, confetti, parallax chrome.
- [ ] Tidak ada "hero" dengan headline marketing di halaman built-in.
- [ ] Maksimal satu aksen warna; status pakai warna semantik.
- [ ] Spacing mengikuti skala 4 px; tidak ada nilai acak.
- [ ] Semua label spesifik ("Save changes", "Delete", "Resume") &mdash; bukan "Submit"/"OK"/"Continue" generik.
- [ ] Empty/error/loading state ada untuk semua panel.
- [ ] Reduced motion, fokus, kontras, dan keyboard lolos.
- [ ] Tidak ada fitur tambahan yang tidak diminta (widget cuaca, news, badge gamifikasi).

## 12. Mobile

- Android: Material 3 dengan palet Fulgens (Surface = Obsidian/Graphite, accent Fur Orange);
  bottom app bar + 5 aksi utama; tab switcher grid model kartu; swipe address bar untuk tab;
  download notification dengan progress (TurboDL).
- iOS: navigasi SF/HIG, bottom bar dengan blursystem material (native), tab switcher; WKWebView;
  menu konteks; Dynamic Type; respect safe area.
- Keduanya: dark mode default mengikuti OS, animasi 60 fps, tombol 44 px, tidak ada fitur yang hilang
  dari desktop kecuali devtools/ekstensi.
