# Seed IR Graph Reconstruction — Bootstrap 13

## Status dan batas

`bibit/ir_graph.un` membangun relasi graph di atas tabel flat AST hasil `bibit/ir_reader.un`. Implementasi seluruhnya ditulis dalam VieUnicorn dan dipanggil setelah `irb_baca(...)` atau `irb_baca_berkas(...)` berhasil.

Modul ini tidak mengubah format `UNICORN26-SEED-IR` 0.1.0 / `flat-ast-v1`. Ia hanya membangun indeks relasi dalam memori. Hasilnya tetap seed AST; bukan `.uobj`, bytecode, SSA, basic block, atau program yang dapat dieksekusi.

## API

- `irg_bangun()` mengembalikan `1` jika graph berhasil dibangun, atau `0` jika struktur relasi ditolak.
- `irg_galat` berisi alasan penolakan terakhir.

### Graph statement

| Tabel | Isi |
|---|---|
| `irg_statement_parent` | Indeks parent statement atau `-1` untuk root |
| `irg_statement_first_child` | Anak pertama atau `-1` |
| `irg_statement_last_child` | Anak terakhir atau `-1` |
| `irg_statement_next_sibling` | Saudara berikutnya atau `-1` |
| `irg_statement_roots` | Daftar root statement yang terurut menurut token awal |
| `irg_statement_root_count` | Jumlah root statement |

Parent direkonstruksi dari `depth` dan rentang token `[start,end]`. Record statement diurutkan berdasarkan token awal terlebih dahulu, karena parser dapat menyerialisasi record blok setelah isi blok selesai diparse. Strategi ini mempertahankan nesting untuk fungsi, `jika/lainnya`, `selama`, `ulang`, `coba/kalau_gagal`, dan `pilih`.

Token awal statement harus unik. Statement bertingkat harus mempunyai parent pada kedalaman tepat satu tingkat di atasnya, dan rentang parent wajib mencakup seluruh rentang anak.

### Graph expression

| Tabel | Isi |
|---|---|
| `irg_expression_child_offsets` | Offset awal daftar edge anak untuk setiap ekspresi |
| `irg_expression_child_counts` | Jumlah edge anak |
| `irg_expression_children` | Edge datar berurutan: left, right, lalu arguments |
| `irg_expression_parent` | Parent tunggal atau `-1` |
| `irg_expression_parent_counts` | Jumlah parent yang ditemukan |
| `irg_expression_root_counts` | Jumlah statement yang memakai ekspresi sebagai root |
| `irg_expression_roots` | Indeks root ekspresi |
| `irg_expression_root_count` | Jumlah root ekspresi |

Setiap node ekspresi harus mempunyai tepat satu parent, atau menjadi root yang dirujuk tepat oleh satu statement. Parent ganda, root yang dipakai banyak statement, node root yang sekaligus menjadi anak, siklus, dan komponen yatim ditolak.

## Urutan pemakaian

```unicorn
#masukan "bibit/lexer.un"
#masukan "bibit/parser.un"
#masukan "bibit/semantic.un"
#masukan "bibit/ir_writer.un"
#masukan "bibit/ir_reader.un"
#masukan "bibit/ir_graph.un"

jika irb_baca_berkas("program.uir") sama dengan 1
    jika irg_bangun() sama dengan 1
        cetak "graph siap diproses"
    lainnya
        cetak irg_galat
    tutup jika
lainnya
    cetak irb_galat
tutup jika
```

## Verifikasi Bootstrap 13

Tes `pengujian-unicorn26-bootstrap.13/ir-graph-tests.un` membuat artefak melalui Writer, membacanya dengan Reader, lalu membangun graph. Tes juga memverifikasi node blok utama serta penolakan root ganda, parent ekspresi ganda, siklus, dan statement tanpa parent.

B13 tidak menghapus bootstrap Go. Compiler/runtime bootstrap masih menjalankan source VieUnicorn. Self-hosting belum dinyatakan selesai.
