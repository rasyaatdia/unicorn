# Standar penulisan VieUnicorn

Dokumen ini melengkapi `SINTAKS.md`. Jika ada perbedaan antara contoh lama dan dokumen ini, ikuti `SINTAKS.md` dan perilaku kompiler dalam paket.

## Gaya kode

- Gunakan Gaya A untuk semua kode baru.
- Satu pernyataan per baris; indentasi empat spasi.
- Tanpa titik dua pada kepala blok dan tanpa titik koma di akhir pernyataan.
- Gunakan penutup blok bernama (`tutup jika`, `tutup selama`, `tutup fungsi`) jika konstruksi mendukungnya.
- Baris kosong memisahkan deklarasi, kelompok fungsi, dan bagian logika.
- Jangan menyatukan beberapa pernyataan dalam satu baris.

## Penamaan

- Fungsi dan variabel: `snake_case` (`baca_pengguna`, `jumlah_item`).
- Konstanta: `HURUF_BESAR` (`BATAS_MAKSIMAL`).
- Nama fungsi bersifat deskriptif dan diawali kata kerja bila menggambarkan tindakan (`baca_berkas`, `hitung_total`).
- Awalan `__` dipakai untuk fungsi bantu internal di pustaka; jangan jadikan nama itu sebagai API publik.

## Tipe dan nilai

- Beri anotasi `teks` atau `desimal` ketika membantu pembaca dan pemeriksaan kompiler.
- Jangan mencampur bilangan bulat dan desimal tanpa konversi eksplisit.
- Dokumentasikan apakah ukuran teks dihitung dalam byte atau karakter. Pustaka teks saat ini menghitung byte.
- Dokumentasikan ukuran larik, rentang indeks, format data, dan perilaku jika kapasitas tidak cukup.

## Fungsi dan galat

- Satu fungsi mengerjakan satu tanggung jawab yang jelas.
- Jelaskan parameter, hasil, efek samping, dan batasan fungsi publik.
- Nyatakan kode galat atau hasil gagal dengan jelas; jangan membuat nilai `0` memiliki banyak arti tanpa dokumentasi.
- Periksa masukan dan batas ukuran sebelum operasi memori atau sistem.
- Fungsi yang memanggil syscall atau memanipulasi alamat harus menyebutkan bahwa fungsinya khusus Linux/ARM64 bila memang demikian.

## Modul dan pustaka

- Gunakan direktori `standar`, `linux`, dan `platform` sesuai lingkupnya.
- Satu file modul untuk satu topik utama; nama file huruf kecil tanpa spasi.
- Modul baru wajib punya komentar deskripsi pada bagian paling atas, daftar dependensi `#masukan` jika ada, serta contoh penggunaan.
- Hindari dependensi melingkar.
- Jangan salin fungsi yang sudah tersedia di modul lain tanpa alasan.
- Jangan menganggap semua modul `standar` otomatis lintas sistem operasi. Target paket ini adalah Linux ARM64.

## Memori, berkas, jaringan, dan utas

- Jelaskan siapa yang memiliki dan membebaskan memori.
- Nyatakan kapasitas, ukuran dalam byte, serta apakah terminator nol dibutuhkan.
- Jangan berbagi data mutable lintas utas tanpa sinkronisasi.
- Bedakan operasi lokal dari operasi yang berkomunikasi melalui jaringan.
- Tangani nilai kembali syscall dan kondisi gagal; jangan mengasumsikan panggilan selalu berhasil.

## Keamanan

- Jangan menyebut fungsi kriptografi aman hanya karena algoritmanya dikenal.
- Cantumkan status audit dan batas penggunaan pada modul keamanan.
- Kunci, nonce, salt, ukuran pesan, dan penggunaan ulang nilai harus dijelaskan.
- Modul yang memiliki komentar `belum diaudit` tidak boleh dipakai untuk melindungi rahasia atau data produksi.
- Hindari mencetak token, kata sandi, kunci, atau data autentikasi ke log.

## Pengujian dan perubahan API

- Setiap fitur baru perlu contoh kecil dan pengujian regresi.
- Perubahan yang mengubah hasil program harus memperbarui berkas emas secara sadar dan disertai alasan.
- Perbaikan sintaks harus menjaga nomor baris sebisa mungkin agar pesan galat tetap berguna.
- Jangan menghapus uji kompatibilitas sintaks lama tanpa keputusan versi yang eksplisit.
- Jika API publik berubah, tulis nama pengganti dan perilaku yang berubah pada catatan perubahan.
