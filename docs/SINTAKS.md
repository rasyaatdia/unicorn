# Sintaks VieUnicorn

**Standar aktif · Gaya A**

Dokumen ini adalah acuan utama untuk menulis VieUnicorn pada paket ini. Gunakan Gaya A: pernyataan dipisahkan oleh baris baru, tanpa `:` di kepala blok dan tanpa `;` di akhir pernyataan. Kompiler masih menyediakan jalur kompatibilitas untuk sintaks lama, tetapi sintaks lama bukan standar untuk kode baru.

## 1. Kerangka program

```un
program "Halo"
    cetak "Halo, dunia!"
selesai
akhir
```

`program` membuka program. `selesai` menutup badan program. `akhir` boleh ditulis sebagai penanda akhir tambahan, tetapi tidak wajib dalam Gaya A. Gunakan indentasi empat spasi untuk isi blok.

## 2. Komentar dan pustaka

```un
# komentar biasa
#masukan <standar.layar>
#masukan "folder/modul.un"
```

`#masukan <nama.modul>` memuat pustaka bawaan. `#masukan "jalur/berkas.un"` memuat berkas proyek; jalurnya dihitung dari direktori kerja kompiler. `#arahan_sekali` di dalam berkas yang dimuat mencegah berkas itu dimasukkan lebih dari sekali.

## 3. Variabel, konstanta, dan nilai bersama

```un
program "Data"
    buat umur = 17
    ubah umur = umur + 1
    tetap BATAS = 100
    bersama jumlah_pengunjung = 0
    cetak umur
    cetak BATAS
selesai
```

- `buat` membuat variabel baru.
- `ubah` mengubah variabel yang sudah ada.
- `tetap` membuat konstanta.
- `bersama` membuat nilai global yang dapat diakses lintas utas. Akses tulis bersama perlu sinkronisasi yang sesuai.

## 4. Tipe data

Tipe ditulis sebagai kata biasa sebelum nama variabel atau parameter.

```un
teks nama = "VieUnicorn"
desimal luas = 3.14
desimal[] ukuran = larik_desimal(4)

fungsi teks salam(teks nama)
    kembalikan "Halo " + nama
tutup fungsi

fungsi desimal dua_kali(desimal nilai)
    kembalikan nilai * 2.0
tutup fungsi
```

Tipe yang didukung secara eksplisit dalam deklarasi antara lain `teks`, `desimal`, dan `desimal[]`. Tipe teks pada pustaka standar dihitung dalam byte; panjang byte bukan jumlah karakter Unicode.

## 5. Operator dan perbandingan

Operator aritmetika: `+`, `-`, `*`, `/`.

Operator bit: `bitdan`, `bitatau`, `bitxor`, `geserkiri`, `geserkanan`.

Perbandingan ditulis dengan kata:

- `lebih dari`
- `kurang dari`
- `sama dengan`
- `bukan` (tidak sama)

Kondisi dapat digabung dengan `dan` dan `atau`. `dan` dievaluasi lebih dahulu daripada `atau`; gunakan tanda kurung untuk memperjelas urutan. Evaluasi sisi kanan dapat dilewati saat hasil sudah pasti. Hasil perbandingan adalah `1` atau `0`.

## 6. Percabangan

```un
program "Percabangan"
    buat skor = 82
    jika skor lebih dari 90
        cetak "A"
    lainnya jika skor lebih dari 75
        cetak "B"
    lainnya
        cetak "Perlu latihan"
    tutup jika
selesai
```

Kepala blok tidak memakai titik dua. Beberapa kondisi dapat dirangkai dengan `lainnya jika`; tutup seluruh rangkaian dengan satu `tutup jika` agar struktur mudah dibaca.

## 7. Perulangan

Perulangan kondisi:

```un
buat angka = 0
selama angka kurang dari 5
    cetak angka
    ubah angka = angka + 1
tutup selama
```

Perulangan rentang:

```un
ulang i dari 1 sampai 10
    cetak i
tutup
```

Batas awal dan akhir pada `ulang` dihitung sekali, dan nilai akhir ikut dijalankan. `berhenti` keluar dari perulangan terdalam; `lanjut` berpindah ke putaran berikutnya.

## 8. Fungsi

```un
program "Fungsi"
    fungsi tambah(a, b)
        kembalikan a + b
    tutup fungsi

    buat hasil = tambah(2, 3)
    cetak hasil
selesai
```

Fungsi dideklarasikan di luar blok lain dan menerima paling banyak delapan parameter. Fungsi yang tidak memakai `kembalikan` menghasilkan `0`. Fungsi boleh dipanggil sebagai pernyataan jika hasilnya tidak diperlukan.

Deklarasi awal fungsi dapat memakai `bakal`:

```un
bakal tambah(a, b)
```

Jumlah dan jenis parameter pada deklarasi `bakal` harus sesuai dengan definisi fungsi.

## 9. Teks dan masukan/keluaran

```un
#masukan <standar.teks>
#masukan <standar.layar>
program "Teks"
    teks nama = "VieUnicorn"
    standar.layar cetak("Halo " + nama)
    standar.layar cetak(panjang(nama))
selesai
```

Fungsi teks yang tersedia antara lain `panjang`, `teks_sama`, `potong`, `cari`, `angka_ke_teks`, `teks_ke_angka`, dan `baca_teks`. Untuk fungsi layar, lihat modul `standar.layar`.

Perhatikan perbedaan bentuk berikut: `cetak nilai` adalah pernyataan keluaran bawaan; `cetak(nilai)` adalah bentuk pemanggilan fungsi bernama `cetak`. Untuk API pustaka, tulis nama ruangnya, misalnya `standar.layar cetak("Halo")`.

## 10. Larik dan akses memori

```un
program "Larik"
    buat angka = larik(3)
    ubah angka[0] = 10
    ubah angka[1] = 20
    ubah angka[2] = 30
    cetak angka[1]
selesai
```

`larik(n)` membuat larik berisi `n` elemen berukuran delapan byte. `larik_desimal(n)` membuat larik desimal. Indeks larik diperiksa saat program berjalan.

`muat8`, `muat64`, `simpan8`, `simpan64`, dan `sistem` adalah operasi tingkat rendah. Alamat atau argumen yang salah dapat menghentikan program.

## 11. Bilangan desimal

```un
program "Desimal"
    desimal jari = 2.5
    desimal luas = 3.14 * jari * jari
    cetak luas
    cetak jadi_bulat(luas)
selesai
```

Konversi yang tersedia: `jadi_desimal(bulat)` dan `jadi_bulat(desimal)`. Fungsi matematika tambahan seperti `des_akar`, `des_eksp`, `des_ln`, `des_sin`, `des_cos`, `des_tanh`, dan `des_sigmoid` tersedia melalui `standar.mengambang`.

## 12. Pilihan banyak

```un
program "Pilihan"
    buat kode = 2
    pilih kode
        kalau 1
            cetak "Satu"
        kalau 2, 3
            cetak "Dua atau tiga"
        selain itu
            cetak "Lainnya"
    tutup
selesai
```

Kasus pertama yang cocok dijalankan. `selain itu` opsional dan harus menjadi kasus terakhir.

## 13. Penanganan kegagalan eksplisit

```un
program "Pemulihan"
    coba
        gagal 5
    kalau_gagal kode
        cetak kode
    tutup
selesai
```

`gagal angka` mengalihkan alur ke `kalau_gagal` terdekat. Mekanisme ini hanya menangkap kegagalan eksplisit; kesalahan bawaan seperti indeks larik di luar batas tidak otomatis ditangkap.

## 14. Fungsi sebagai nilai dan utas

```un
program "Fungsi Sebagai Nilai"
    fungsi tambah(a, b)
        kembalikan a + b
    tutup fungsi

    buat kerja = ambil_fungsi tambah
    buat hasil = jalankan kerja(2, 3)
    cetak hasil
selesai
```

`ambil_fungsi nama` mengambil fungsi biasa sebagai nilai; `jalankan` memanggilnya. Fungsi bawaan kompiler serta fungsi dengan parameter atau hasil teks belum dapat diambil sebagai nilai.

Contoh menjalankan fungsi pada utas lain:

```un
#masukan <standar.utas>
program "Utas"
    fungsi kerja(bekal)
        kembalikan bekal * 2
    tutup fungsi

    buat u = utas_baru(ambil_fungsi kerja, 21)
    buat hasil = utas_tunggu(u)
    cetak hasil
selesai
```

Fungsi kerja harus mempunyai tepat satu parameter. Data yang diakses banyak utas harus dilindungi dengan primitif sinkronisasi yang sesuai.

## 15. Objek

```un
program "Objek"
    objek AplikasiA jenis="komunikasi" pesan="ya"
    objek AplikasiB jenis="komunikasi" pesan="ya" bayar="ya"
    jika AplikasiA serupa AplikasiB
        cetak 1
    tutup jika
selesai
```

- `serupa`: nilai sifat `jenis` sama; kedua objek wajib memiliki sifat itu.
- `hampir`: setidaknya satu sifat dan nilainya sama.
- `persis`: semua sifat dan nilainya sama; urutan sifat tidak berpengaruh.

Perbandingan objek dilakukan terhadap nilai properti saat program berjalan. Urutan deklarasi properti tidak memengaruhi operator `persis`.

## 16. Aturan penulisan wajib

1. Satu pernyataan per baris.
2. Gunakan indentasi empat spasi secara konsisten.
3. Jangan menambahkan `:` pada kepala blok.
4. Jangan menambahkan `;` di akhir pernyataan.
5. Gunakan penutup bernama: `tutup jika`, `tutup selama`, dan `tutup fungsi`.
6. Pakai nama `snake_case` untuk fungsi dan variabel; konstanta ditulis `HURUF_BESAR`.
7. Muat pustaka yang diperlukan saja.
8. Hindari akses memori mentah kecuali memang dibutuhkan dan batasnya jelas.

## 17. Batas kompiler dan target

Batas yang dicatat dalam sumber kompiler: 64 variabel lokal, 256 fungsi, 1.000 konstanta, dan kedalaman blok bersarang 30. Biner bibit dalam paket ini ditujukan untuk Linux ARM64 (AArch64). Biner ARM64 tidak dapat dijalankan langsung pada Linux x86-64 tanpa lingkungan/emulator ARM64.

Sintaks lama masih diterima untuk kompatibilitas. Jangan menggunakannya pada contoh baru, dokumentasi baru, atau pustaka baru.
