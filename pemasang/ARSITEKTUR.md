# Arsitektur Pemasang Unicorn26

## Tujuan

Unicorn26 adalah pemasang dan pengelola lingkungan VieUnicorn 26. Paket `unicorn26` bukan bahasa pemrograman dan bukan compiler. Paket ini memasang alat pemeriksa perangkat, memilih distribusi compiler yang cocok, mengunduhnya, memverifikasi integritasnya, memasangnya, dan mengelola pembaruan.

## Identitas

- Nama paket Termux: `unicorn26`
- Nama perintah pemasang: `unicorn`
- Perintah awal: `unicorn mulai`
- Perintah compiler setelah pemasangan: `unicorn` (dengan subperintah bahasa/compiler yang ditentukan proyek)
- Proyek: VieUnicorn 26
- Pemilik: Rasya

## Alur utama

1. Pengguna memasang paket kecil `unicorn26` melalui pengelola paket sistem.
2. Pengguna menjalankan `unicorn mulai`.
3. Pemasang mengidentifikasi sistem operasi, lingkungan eksekusi, arsitektur, ABI, kemampuan CPU, memori, penyimpanan, dan kemampuan GPU yang dapat dibaca tanpa hak root.
4. Pemasang membandingkan hasil pemeriksaan dengan katalog distribusi yang ditandatangani.
5. Pemasang memilih paket paling cocok; jika akselerator tidak tersedia atau tidak kompatibel, gunakan jalur CPU yang didukung.
6. Pemasang mengunduh komponen yang diperlukan saja.
7. Setiap berkas diverifikasi melalui hash dan tanda tangan sebelum dipasang.
8. Pemasang menguji instalasi, mencatat manifest komponen, lalu menampilkan cara menjalankan compiler.

## Prinsip keselamatan dan kompatibilitas

- Tidak meminta root untuk pemasangan di Termux.
- Tidak menganggap semua GPU bisa dipakai untuk komputasi umum.
- Tidak mengunduh atau menjalankan biner sebelum verifikasi integritas dan asal.
- Tidak memilih paket hanya berdasarkan nama SoC; gunakan OS, ABI, arsitektur, fitur instruksi, dan antarmuka runtime yang benar-benar tersedia.
- Deteksi perangkat bersifat kemampuan-terukur: informasi yang tidak dapat dibaca ditandai tidak diketahui, bukan ditebak.
- Sediakan jalur CPU dan pesan jelas bila tidak ada distribusi yang cocok.
- Unduhan dapat dilanjutkan dan kegagalan tidak merusak instalasi yang sudah ada.
- Simpan manifest versi agar pembaruan dan penghapusan dapat dilakukan dengan aman.

## Lingkup tahap pertama

Tahap pertama menargetkan Termux Android ARM64 sebagai platform pengembangan dan pengujian. Dukungan Linux PC, Windows, macOS, ARM 32-bit, dan x86-64 ditambahkan setelah masing-masing memiliki pemeriksa, format paket, dan pengujian yang sesuai.

## Perintah rancangan

- `unicorn mulai` — pemeriksaan dan pemasangan awal.
- `unicorn periksa` — tampilkan ringkasan perangkat dan kompatibilitas.
- `unicorn perbarui` — periksa dan pasang pembaruan.
- `unicorn status` — tampilkan komponen yang terpasang.
- `unicorn hapus` — hapus komponen yang dikelola pemasang.

## Batas tanggung jawab

Pemasang ini terpisah dari implementasi bahasa dan compiler VieUnicorn 26. Format paket, nama artefak, versi compiler, dan checksum harus mengikuti metadata rilis compiler yang benar; pemasang tidak boleh mengarang atau mengasumsikan nama artefak.
