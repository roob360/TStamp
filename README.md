# TStamp

Menambahkan timestamp, lokasi, hashtag, dan logo pada foto, untuk laporan logbook.
Ditulis dengan Rust murni (egui), berjalan di browser lewat WASM.

Buka [roob360.github.io/TStamp/app](https://roob360.github.io/TStamp/app/) di HP, tablet, atau komputer. Semua diproses di browser, foto tidak diunggah.
Bisa dipasang sebagai aplikasi (PWA) dan dibuka tanpa internet: tombol Pasang di Chrome atau Edge, Bagikan lalu Tambah ke Layar Utama di Safari iPhone.

Versi Windows (`TStamp.exe`) di [halaman Rilis](https://github.com/roob360/TStamp/releases) tidak diperbarui lagi; pakai versi web.

## Fitur

- Input foto lewat drag and drop, Ctrl+V, atau tombol Tambah foto. Banyak foto sekaligus; orientasi EXIF dihormati.
- Tanggal dan jam per foto, atau diterapkan ke semua / foto yang dicentang.
- Jam acak dalam rentang (default 09.00 sampai 17.00), bisa berurutan naik per tanggal.
- Batch tanggal: ganti hari tiap N foto, atau sebar foto merata ke rentang tanggal; opsi lewati Sabtu dan Minggu.
- Shift siang, malam (melewati 00.00, jam setelahnya otomatis tanggal berikutnya), atau rentang kustom; bisa diganti per foto.
- Nama file dengan pola: `{nama}` `{no}` `{tanggal}` `{jam}` `{lokasi}`, nomor mulai dan digit.
- Kelola foto: urutkan menurut nama atau waktu, balikkan, naik/turun, gandakan, kosongkan, urut ulang dengan drag.
- Posisi 9 titik, ukuran, margin, warna, transparansi, bayangan, kotak latar, format tanggal dan jam.
- Per foto: lokasi, hashtag, posisi, ukuran, sembunyikan logo atau teks, nama file output.
- Simpan satu foto, simpan semua (folder di Windows, satu ZIP di web), atau salin ke clipboard.
- Pengaturan diingat (file di Windows, localStorage di web).

Klik kanan pada pratinjau atau foto di daftar untuk menu cepat.

Pintasan: Ctrl+V tempel gambar atau file foto, Ctrl+C salin, Ctrl+S simpan, Ctrl+Shift+S simpan semua, Delete hapus, panah atas/bawah pilih foto.

## Membangun dan merilis (semua lokal)

Butuh [Rust](https://rustup.rs), target WASM, dan trunk (sekali saja):

```
rustup target add wasm32-unknown-unknown
cargo install trunk --locked
```

```
cargo run --release          # jalankan di desktop
cargo test                   # uji inti
.\build.ps1                  # uji + dist\TStamp.exe + docs\app (web)
```

- Web: commit `docs/app` lalu push; GitHub Pages menyajikan folder `docs` (Settings, Pages, branch main, folder /docs).
- Rilis: `.\rilis.ps1 v2.0.0` membuat rilis GitHub dari `dist\TStamp.exe` (butuh `gh` yang sudah login).
- Uji web lokal: `trunk serve`, buka http://127.0.0.1:8080/TStamp/app/

## Struktur

- `src/core.rs`: tanggal, jam, format, jam acak (tanpa UI).
- `src/stamp.rs`: baca gambar, gambar teks/kotak/logo, simpan JPG/PNG.
- `src/platform.rs`: bagian yang beda desktop dan web (dialog file, thread/async, clipboard, ZIP).
- `src/ui.rs`: tema dan komponen bersama (kartu, tombol, saklar, segmented, ikon).
- `src/app.rs`: antarmuka.
- `web/`: halaman, manifest, ikon, dan service worker PWA.
- `assets/`: font Roboto (teks stempel) dan Inter (antarmuka), keduanya SIL OFL, ditanam ke dalam program.

Catatan: pilihan font sistem (Segoe UI, Arial, dll.) dihapus karena web tidak punya akses ke font sistem; teks selalu memakai Roboto.
