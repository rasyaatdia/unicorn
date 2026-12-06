# Kontrak IR Writer seed — Bootstrap 10

## Status

`bibit/ir_writer.un` adalah IR Writer tahap awal yang ditulis dalam VieUnicorn. Ia memvalidasi sumber lewat `ps_analisis(sumber)` dan `sm_analisis()` sebelum membuat serialisasi. API:

- `iw_analisis(sumber)` mengembalikan `1` saat parse + semantic lolos, atau `0` saat ditolak. Pesan tersedia di `iw_galat`.
- `iw_serialisasi(sumber, target)` membuat teks format seed IR dari AST yang sudah disiapkan oleh `iw_analisis`/`ps_analisis`.
- `iw_tulis(sumber, jalur, target)` memvalidasi, menserialisasi, menulis berkas, lalu mengembalikan panjang teks hasil; `0` berarti sumber ditolak.

## Format

Identitas: `UNICORN26-SEED-IR`, versi `0.1.0`, skema `flat-ast-v1`. Ekstensi yang disarankan: `.uir`.

Dokumen JSON memiliki kunci berikut:

| Kunci | Arti |
|---|---|
| `format`, `version`, `schema` | Identitas format dan skema |
| `target` | Label target metadata dari pemanggil; belum memicu lowering |
| `source_bytes` | Panjang sumber menurut builtin `panjang` |
| `source_hash_djb2` | Hash DJB2 untuk identifikasi ringan, bukan hash keamanan |
| `statement_count` | Jumlah node pada `ps_ast` |
| `expression_count` | Jumlah node pada `pe_ast` |
| `token_locations` | Larik pasangan `[baris, kolom]` berbasis 1 untuk tiap token |
| `statements` | Larik record pernyataan |
| `expressions` | Larik record ekspresi |

### Record pernyataan

Setiap record adalah larik 9-slot:

`[kind, start, end, depth, label, expression_id, metadata, line, column]`

Ini mempertahankan tujuh slot `ps_ast` dan menambahkan baris/kolom token awal. `expression_id` berupa `null` ketika tidak memiliki ekspresi. `metadata` tetap mengikuti slot ketujuh AST seed (misalnya jumlah parameter fungsi atau `-1`).

### Record ekspresi

Setiap record adalah larik 5-slot:

`[kind, text, left_id, right_id, argument_ids]`

Indeks anak mengacu pada `expressions`. `left_id`/`right_id` bernilai `null` jika tidak ada. `argument_ids` adalah daftar indeks dari linked-list argumen `pe_daftar_arg`.

## Batas interoperabilitas

Format ini **tidak sama dengan** `.uobj` produksi. `.uobj` menggunakan `UNICORN26-IR` 0.1.0, dengan objek JSON `Artifact` yang menyimpan `frontend.Program` Go dan SHA-256 sumber. `.uir` menggunakan AST internal seed VieUnicorn dan hash DJB2. Jangan mengganti nama `.uir` menjadi `.uobj`; `unicorn26 run` dan `dump-ir` belum menerima format ini.

Belum ada reader seed, verifier checksum, bytecode, instruksi SSA, basic block, register allocation, atau target-specific lowering. Writer masih memakai builtin I/O dari VM bootstrap Go. Bootstrap 10 merupakan awal tahap migrasi 4, bukan penyelesaian migrasi IR dan bukan self-hosting.
