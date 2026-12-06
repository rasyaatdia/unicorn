# Kontrak IR Reader seed — Bootstrap 12

## Status

`bibit/ir_reader.un` adalah pembaca awal format seed IR yang ditulis dalam VieUnicorn. Implementasi membaca dokumen JSON, membangun pohon nilai sementara, memvalidasi kontrak `UNICORN26-SEED-IR` 0.1.0 / `flat-ast-v1`, lalu merekonstruksi tabel AST datar.

API utama:

- `irb_baca(dokumen)` mengembalikan `1` jika dokumen diterima, atau `0` jika ditolak.
- `irb_baca_berkas(jalur)` membaca berkas `.uir`, lalu menjalankan validasi yang sama.
- `irb_galat` berisi alasan penolakan terakhir.

## Hasil pembacaan

Setelah `irb_baca` berhasil, tabel berikut tersedia:

| Nama | Isi |
|---|---|
| `irb_target` | Label target dari metadata Writer |
| `irb_source_bytes` | Panjang sumber dari metadata |
| `irb_source_hash_djb2` | Hash DJB2 dalam bentuk teks |
| `irb_statement_count` | Jumlah record pernyataan |
| `irb_expression_count` | Jumlah record ekspresi |
| `irb_token_count` | Jumlah lokasi token yang benar-benar terisi |
| `irb_token_locations` | Pasangan baris/kolom, dua slot per token |
| `irb_statements` | Record pernyataan datar, sembilan slot per record |
| `irb_expressions` | Record ekspresi datar, lima slot per record |
| `irb_expression_arg_offsets` | Offset awal argumen per ekspresi |
| `irb_expression_arg_counts` | Jumlah argumen per ekspresi |
| `irb_expression_args` | Seluruh indeks argumen dalam satu larik datar |

Slot `null` untuk indeks anak atau ekspresi dibaca sebagai `-1` di tabel hasil. Argumen ekspresi dipisahkan dari lima slot utama melalui offset dan jumlah agar daftar argumen tetap dapat dibaca tanpa objek bersarang.

## Validasi yang dilakukan

- Identitas format, versi, dan skema harus cocok persis.
- Bidang wajib harus tersedia dan tidak boleh duplikat.
- Tiga bagian utama harus berupa larik.
- Jumlah record harus sama dengan metadata.
- Record pernyataan harus memiliki sembilan slot.
- Record ekspresi harus memiliki lima slot.
- Referensi ekspresi dan argumen harus berada dalam rentang indeks yang sah.
- Lokasi token harus berupa pasangan baris/kolom.
- JSON terpotong, record rusak, dan dokumen di atas 1 MiB ditolak.
- Kedalaman objek/larik dibatasi 128 tingkat.

## Kompatibilitas dengan Writer Bootstrap 10 dan 12

Writer B10 mengalokasikan `lx_token_baris` dan `lx_token_kolom` berdasarkan ukuran sumber, bukan jumlah token aktual. Akibatnya, bagian akhir `token_locations` dari Writer B10 dapat berisi pasangan padding `[0,0]`. Reader menerima padding nol hanya jika seluruh pasangan setelahnya juga `[0,0]`, lalu memangkasnya dari `irb_token_locations`. Perilaku ini mempertahankan kompatibilitas dengan artefak Writer B10 dan artefak Writer B12. Pasangan setengah nol atau token nonnol setelah padding ditolak.

## Dukungan string JSON pada Bootstrap 12

Reader mendukung escape string JSON standar: `\"`, `\\`, `\/`, `\b`, `\f`, `\n`, `\r`, `\t`, dan `\uXXXX`. Pasangan surrogate UTF-16 yang sah digabung menjadi satu scalar Unicode. Digit heksadesimal yang rusak, surrogate tinggi/rendah tanpa pasangan, dan karakter kontrol mentah U+0000 sampai U+001F ditolak.

Writer B12 menulis karakter kontrol sebagai escape JSON `\u00XX`, bukan escape Go `\xNN`. Teks Unicode UTF-8 yang valid diteruskan dalam bentuk UTF-8.

Reader mengembalikan struktur AST seed datar. Ia belum mengubah `.uir` menjadi `.uobj`, tidak menjalankan program dari artefak, dan belum menghasilkan bytecode, SSA, basic block, atau kode native. VM bootstrap Go tetap dipakai untuk menjalankan sumber VieUnicorn.

## Round-trip Bootstrap 12

Tes membandingkan seluruh slot AST pernyataan, seluruh slot AST ekspresi, daftar `argument_ids`, dan target teks setelah Writer menulis `.uir` dan Reader membacanya kembali. Runtime menyediakan primitive `huruf_dari_kode` dan `kode_huruf` untuk konversi scalar Unicode yang divalidasi.

## Parser JSON generik untuk format seed lain

B28 memisahkan parsing JSON dari validasi skema AST:

- `irb_parse(dokumen)` hanya mem-parse JSON menjadi pohon node generik dan
  memeriksa batas ukuran, kedalaman, serta tidak adanya data tambahan.
- `irb_baca(dokumen)` memanggil `irb_parse` lalu tetap menjalankan
  `irb_validasi()` untuk kontrak `flat-ast-v1` seperti sebelumnya.

Pemisahan ini dipakai oleh `bibit/ir_cfir_artifact.un` untuk membaca skema
CFIR-1 tanpa melemahkan validasi `.uir` yang sudah ada.
