# Seed IR Verifier & Canonical Fingerprint — Bootstrap 15

## Status dan urutan pemakaian

`bibit/ir_verify.un` adalah verifier bentuk AST seed yang ditulis dalam VieUnicorn. Modul dipanggil setelah `irb_baca(...)` atau `irb_baca_berkas(...)` berhasil. Verifier membangun ulang graph melalui `irg_bangun()`, memeriksa kontrak node, lalu menghasilkan fingerprint struktural untuk semua expression. Ia tidak mengubah tabel Reader maupun dokumen `.uir`.

Urutan modul:

```unicorn
#masukan "bibit/lexer.un"
#masukan "bibit/parser.un"
#masukan "bibit/semantic.un"
#masukan "bibit/ir_writer.un"
#masukan "bibit/ir_reader.un"
#masukan "bibit/ir_graph.un"
#masukan "bibit/ir_verify.un"
```

Contoh:

```unicorn
jika irb_baca_berkas("program.uir") sama dengan 1
    jika irv_verifikasi() sama dengan 1
        cetak "IR lolos verifikasi"
        cetak irv_fingerprint_count
    lainnya
        cetak irv_galat
    tutup jika
lainnya
    cetak irb_galat
 tutup jika
```

## API dan keluaran

- `irv_verifikasi()` mengembalikan `1` jika Reader, graph, kontrak node, dan fingerprint selesai; selain itu `0`.
- `irv_galat` berisi penjelasan penolakan terakhir.
- `irv_selesai` bernilai `1` setelah pipeline verifier berhasil.
- `irv_statement_validated` dan `irv_expression_validated` menghitung node yang tervalidasi.
- `irv_fingerprint_count` menghitung expression yang mendapat fingerprint.
- `irv_expression_fingerprints[i]` berisi hash struktural kanonis untuk node expression ke-i.

## Kontrak expression

Verifier memeriksa bentuk node yang dikenal oleh parser seed:

| Kind | Bentuk wajib |
|---|---|
| `angka`, `teks`, `boolean`, `nama` | leaf tanpa edge; boolean harus `benar` atau `salah` |
| `unary` | satu anak kiri, operator `-` atau `bukan` |
| `binary` | anak kiri dan kanan, operator dari tabel Pratt seed |
| `panggilan` | target kiri atau nama panggilan khusus; tidak memakai slot kanan |
| `jalankan` | target kiri; tidak memakai slot kanan |
| `indeks` | target kiri dan indeks kanan |
| `anggota` | induk kiri dan nama properti |
| `larik` | item hanya pada `argument_ids` |
| `rentang` | batas kiri/kanan dan nama iterator |
| `deklarasi` | nama dan nilai kanan |
| `penugasan` | target kiri, nilai kanan, operator `=` |
| `deklarasi_tipe` | nilai kanan dan payload `tipe:nama` |
| `objek` | nama dan sedikitnya satu anak `properti` |
| `properti` | nama properti dan nilai kiri |

Graph Reader harus lebih dahulu memastikan semua edge berada dalam rentang, tidak memiliki parent ganda, tidak memiliki siklus, dan setiap expression berada dalam satu forest yang berakar pada statement.

## Kontrak statement

Verifier menerima jenis statement yang dikeluarkan parser seed: `program`, `jika`, `lainnya_jika`, `lainnya`, `selama`, `ulang`, `fungsi`, `bakal`, `coba`, `tangkap`, `pilih`, `buat`, `tetap`, `bersama`, `ubah`, `deklarasi_tipe`, `cetak`, `kembalikan`, `gagal`, `objek`, `berhenti`, `lanjut`, `penugasan`, `pernyataan_ekspresi`, dan `pernyataan`.

Jenis statement yang membawa expression diperiksa terhadap node yang sesuai: deklarasi, assignment, deklarasi bertipe, rentang iterator, objek, atau panggilan. `fungsi`/`bakal` wajib mempunyai nama dan metadata jumlah parameter. Metadata `-1` dipertahankan sebagai sentinel untuk statement yang tidak membawa data tambahan.

## Canonical fingerprint

Fingerprint dibuat secara iteratif postorder agar tidak bergantung pada urutan indeks node di dalam `.uir` dan tidak memakai rekursi bahasa. Encoding sebelum hash memuat:

- panjang dan isi `kind`;
- panjang dan isi teks node;
- jumlah edge anak;
- fingerprint setiap anak menurut urutan edge kiri, kanan, lalu argumen.

Encoding memakai pemisah dan panjang eksplisit untuk mengurangi ambiguitas penggabungan string. Hasil `hash_djb2` deterministik: struktur dan payload identik dengan urutan edge identik menghasilkan fingerprint yang sama. Urutan operand tidak ditukar, sehingga `2 + 3` dan `3 + 2` tetap mempunyai fingerprint berbeda. `hash_djb2` bukan hash kriptografis; fingerprint hanya dipakai untuk identitas struktural seed, bukan integritas keamanan atau tanda tangan artefak.

Canonicalization B15 bersifat representasional: ia tidak menulis ulang node, tidak mengurutkan operand, dan tidak melakukan optimasi baru. Transformasi executable tetap berada pada overlay B14.

## Batas

- Ini bukan verifikasi tipe penuh atau type inference.
- Tidak ada constant propagation, SSA, basic block, dead-code elimination, lowering ke `.uobj`, bytecode, VM `.uir`, atau code generation.
- Verifier tidak menyatakan AST seed sebagai program yang dapat dieksekusi produksi.
- Runtime/compiler bootstrap Go tetap dipakai; proyek belum self-hosting.

## Pengujian

`pengujian-unicorn26-bootstrap.15/ir-verify-tests.un` menguji keadaan sebelum Reader, fixture Writer/Reader, validasi semua node, jumlah node, fingerprint lengkap dan deterministik, non-mutasi AST, sensitivitas urutan operand, serta penolakan bentuk expression/statement yang rusak.
