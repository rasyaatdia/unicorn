# Seed Frontend VieUnicorn 26

Pencipta dan pengembang: **Rasya**.

## Berkas

- `bibit/lexer.un`: tokenisasi sumber menjadi pasangan jenis/nilai, disertai peta baris dan kolom untuk setiap token.
- `bibit/parser.un`: parser struktur rekursif Gaya A dan Pratt parser ekspresi.
- `bibit/semantic.un`: Semantic Analyzer tahap-3.
- `bibit/sumber.un`: seed yang memuat dan menjalankan lexer, parser, semantic analyzer, dan IR Writer seed Unicorn.
- `bibit/ir_writer.un`: serialisasi AST datar seed ke format `UNICORN26-SEED-IR` 0.1.0 (`.uir`); kontraknya didokumentasikan di `docs/SEED-IR.md`.

## Kontrak parser struktur

`ps_analisis(sumber)` menjalankan lexer lalu memvalidasi susunan pernyataan serta blok. Fungsi mengembalikan jumlah node positif bila sumber diterima, dan `0` bila ditolak; pesan kesalahan disimpan pada `ps_galat`.

`ps_ast` adalah larik datar dengan tujuh slot per pernyataan:

1. jenis pernyataan;
2. indeks token awal;
3. indeks token akhir;
4. kedalaman blok;
5. label atau nama;
6. indeks akar AST ekspresi, atau `-1` bila belum terhubung;
7. metadata tambahan: jumlah parameter untuk node `fungsi`/`bakal`, atau `-1` untuk node lain.

Node blok dicatat setelah anak-anaknya. Kontrak 7-slot dipertahankan pada Bootstrap 10; writer seed menserialisasikan seluruh slot tanpa mengubah layout AST.

- Rangkaian `jika` membentuk node tersendiri untuk `lainnya_jika` dan `lainnya`; setiap cabang memiliki rentang token dan scope independen.
- `ulang nama dari batas_awal sampai batas_akhir` membentuk node `ulang` dan ekspresi `rentang`; node menyimpan nama pencacah, ekspresi batas awal/akhir, dan rentang scope iterasi.
- `coba` wajib memiliki `kalau_gagal nama`. Cabang penanganan membentuk node `tangkap` yang menyimpan nama binding kode kegagalan dan rentang scope terpisah.
- `objek Nama kunci=nilai ...` membentuk simbol objek dan ekspresi `objek` berisi node `properti` yang masing-masing menautkan ekspresi nilainya.
- Header `fungsi` dan `bakal` memvalidasi nama/jenis parameter, tanda baca, duplikasi, dan batas delapan parameter; jumlah parameter disimpan pada metadata node.

## Kontrak lokasi sumber

Lexer mempertahankan format token dua-slot yang sudah ada. Array paralel `lx_token_baris` dan `lx_token_kolom` menyimpan posisi token berbasis 1. Diagnostik parser dan beberapa diagnostik semantik menggunakan peta tersebut sehingga pesan menyebut `baris N, kolom M`. Kolom dihitung dalam byte sumber; tab dihitung satu kolom. Lokasi semantik saat ini menunjuk awal pernyataan yang sedang dianalisis, bukan selalu karakter persis pada nama/operator yang bermasalah.

## Kontrak Pratt parser ekspresi

`pe_analisis(sumber)` mengembalikan jumlah node AST positif, `0` bila ekspresi ditolak, menyimpan akar pada `pe_akar`, dan diagnostik pada `pe_galat`.

`pe_ast` adalah larik datar dengan enam slot per node: jenis node, teks/operator/nama, anak kiri, anak kanan, awal daftar argumen, dan jumlah argumen. Daftar argumen/elemen disimpan sebagai tautan pada `pe_daftar_arg`; `pe_arg_n(node, indeks)` mengambil anak berdasarkan urutan.

Pratt parser menangani literal angka/teks/boolean, nama, tanda kurung, unary `-` dan `bukan`, operator aritmetika, perbandingan kata, `dan`/`atau`, operator bit, literal larik, pemanggilan fungsi, indeks larik/teks, akses anggota, `ambil_fungsi`, `jalankan`, serta bentuk pustaka `standar.layar cetak(...)`. Prioritas operator mengikuti `docs/SINTAKS.md` dan parser referensi bootstrap. AST rentang dan objek dipakai oleh parser struktur untuk merepresentasikan header/pernyataan khusus.

## Kontrak Semantic Analyzer tahap-3

`sm_analisis()` dijalankan setelah `ps_analisis(sumber)` berhasil. Fungsi mengembalikan `1` jika lolos, `0` jika ditolak, dan menulis alasan ke `sm_galat`.

Semantic tahap-3 mempertahankan pemeriksaan tahap-2: simbol fungsi/prototipe, resolusi nama global/lokal/parameter, penggunaan sebelum deklarasi, deklarasi ganda, assignment ke konstanta, tipe dasar, argumen fungsi, operasi aritmetika, dan konteks `kembalikan`/`berhenti`/`lanjut`. Perluasan Bootstrap 9 menambahkan:

- scope terpisah untuk `lainnya` dan `lainnya jika`;
- simbol iterator lokal untuk `ulang`, pemeriksaan nama dan tipe numerik pada kedua batas;
- binding lokal kode kegagalan khusus pada cabang `tangkap`;
- simbol objek dan resolusi nama pada ekspresi nilai properti.

## Batasan yang belum boleh diklaim selesai

1. Parser seed belum memodelkan setiap bentuk pernyataan dan semua konstruksi bahasa ke AST produksi penuh.
2. Sistem tipe seed masih terbatas pada tipe dasar; inferensi tipe lengkap, tipe larik/objek mendalam, generic, dan analisis return-path untuk loop/exception/switch belum tersedia.
3. Semantik objek masih terbatas pada pemeriksaan simbol dan ekspresi properti; validasi semua aturan kesetaraan objek belum dipindahkan ke seed.
4. Impor terverifikasi dan verifikasi nama API pustaka belum lengkap.
5. AST seed kini dapat diserialisasikan oleh kode Unicorn ke format antara `.uir`, tetapi belum diterjemahkan ke format produksi `.uobj`.
6. Reader `.uir`, IR writer/reader `.uobj` produksi, VM produksi, dan backend masih menggunakan implementasi Go. Seed tetap dijalankan oleh VM bootstrap Go; proyek belum self-hosting.

Semua berkas pengujian dan laporan berada di luar folder `unicorn26`.
