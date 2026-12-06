# Berkontribusi pada VieUnicorn 26

makasiii udah tertarik ngebantu pengembangan Unicorn 26. Dokumen ini jelasin alur kontribusi yang menjaga konsistensi bahasa, compiler bootstrap, runtime, pustaka, dan dokumentasi.

## Sebelum mengubah kode

1. Baca duluu yaa [kontrak sintaks](docs/SINTAKS.md) sebelum mengubah parser atau perilaku bahasa.
2. Baca dulu yaaa[arsitektur](docs/ARSITEKTUR.md) dan [status bootstrap](docs/BOOTSTRAP.md) untuk memahami komponen yang udah ada dan batas yang blum selesai.
3. lihat/periksa [status migrasi Go](docs/MIGRASI-GO.md) sebelum memindahkan komponen compiler dari Go ke VieUnicorn.
4. Periksa `pustaka/manifest.json` dan [katalog pustaka](docs/PUSTAKA.md) sebelum menambah atau mengubah API modul standar.

gaboleh menganggap nama modul dalam katalog sebagai bukti bahwa implementasinya sudah tersedia yeee. Status `catalogued-pending` berarti metadata modul tercatat, tapi harus implementasi runtime belum tersedia semua nya.

## Menyiapkan lingkungan

Kompiler bootstrap Go membutuhkan Go 1.23 atau lebih baru. Native CFIR Runner dan Native Host ABI membutuhkan compiler C11 seperti GCC atau Clang.

```sh
go version
cc --version
make test
make build
make examples
```

Perintah `make test` menjalankan tes Go dan tes native Host ABI. Tes Host ABI menggunakan direktori sementara absolut agar pemeriksaan `fs.absolute_path` konsisten pada berbagai direktori kerja.

## Pedoman perubahan

- Pertahankan sintaks publik Gaya A, kecuali perubahan kontrak memang dibahas dan didokumentasikan.
- Hindari perubahan diam-diam pada format `.uobj`, `.uir`, CFIR, Host ABI, layout AST, maupun opcode.
- Jangan membuat stub API pustaka yang seolah-olah berfungsi tetapi sebenarnya mengembalikan nilai palsu.
- Berikan diagnostik yang jelas untuk sintaks, nama, tipe, impor, batas indeks, dan kegagalan runtime.
- Pertimbangkan batas ukuran, overflow, input UTF-8, keamanan filesystem, dan kemampuan lintas platform.
- Jangan menyatakan fitur sebagai selesai hanya karena source dapat dikompilasi. Sertakan uji perilaku yang relevan.
- Perbarui dokumen arsitektur, sintaks, pustaka, platform, atau migrasi bila perubahan mengubah kontraknya.
- Jangan menghapus batasan yang sudah didokumentasikan tanpa bukti implementasi dan pengujian pengganti.

## Menambahkan tes

Tes Go diletakkan dekat paket yang diuji dengan akhiran `_test.go`. Fixture program VieUnicorn disimpan di `testdata/`. Contoh pengguna yang dimaksudkan untuk dibaca dan dijalankan disimpan di `contoh/`.

Pisahkan dua tujuan tersebut: file `testdata/` adalah bahan pengujian/regresi, sedangkan `contoh/` adalah demonstrasi sintaks dan penggunaan. Jangan mengklaim seluruh fixture telah diuji hanya karena beberapa contoh berhasil dijalankan.

Untuk menambahkan tes Host ABI, gunakan `native/tests/` dan pastikan hasilnya berjalan melalui `make test-native-hostabi`. Untuk perubahan CFIR Runner, tambahkan fixture sesuai perilaku yang didukung dan jelaskan batas kompatibilitasnya pada dokumentasi native.

## Pull request

Sebuah pull request yang baik sebaiknya memuat:

- ringkasan masalah dan alasan perubahan;
- komponen yang terdampak;
- contoh sebelum/sesudah bila perubahan menyentuh sintaks atau API;
- perintah pengujian yang benar-benar dijalankan dan hasilnya;
- keterbatasan atau pekerjaan lanjutan yang belum selesai.

Jangan mencantumkan hasil pengujian yang tidak dijalankan. Bila pengujian tidak dapat dilakukan pada platform tertentu, tuliskan batas tersebut secara eksplisit.

## Lisensi kontribusi

Kontribusi yang dimasukkan ke repositori ini didistribusikan di bawah GNU General Public License v3.0, sesuai `LICENSE`. Dengan mengirimkan kontribusi, pastikan kamu memiliki hak untuk melisensikan perubahan tersebut di bawah lisensi itu.
