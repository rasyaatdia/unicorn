# Seed IR Lowering & Virtual Instruction Stream — Bootstrap 16

## Status dan urutan

`bibit/ir_lower.un` menerima tabel AST `flat-ast-v1` dari Reader B11/B12. Sebelum menurunkan, fungsi `irl_turunkan()` menjalankan ulang `irv_verifikasi()`, yang membangun Graph B13 dan memeriksa kontrak node B15. Hasil lowering disimpan sebagai tabel instruksi datar VIR-0 yang seluruhnya dibuat dengan VieUnicorn.

Urutan modul:

```unicorn
#masukan "bibit/lexer.un"
#masukan "bibit/parser.un"
#masukan "bibit/semantic.un"
#masukan "bibit/ir_writer.un"
#masukan "bibit/ir_reader.un"
#masukan "bibit/ir_graph.un"
#masukan "bibit/ir_verify.un"
#masukan "bibit/ir_lower.un"
```

## Bentuk record instruksi

Setiap instruksi memakai tujuh slot pada `irl_instructions`, dengan indeks dasar `instruction_id * 7`:

| Slot | Isi |
|---:|---|
| 0 | `opcode` — nama instruksi VIR-0 |
| 1 | `operand` — nama, literal teks, properti, atau payload |
| 2 | `immediate` — angka langsung, biasanya jumlah argumen atau parameter |
| 3 | `statement_id` — indeks statement pada tabel Reader; `-1` untuk `HALT` |
| 4 | `expression_id` — indeks expression pada tabel Reader; `-1` untuk instruksi statement |
| 5 | `source_token` — token awal statement asal |
| 6 | `stack_height_after` — tinggi operand stack setelah instruksi |

Instruksi disusun menurut token awal statement. Expression ditelusuri postorder memakai edge Graph; target panggilan statis dan target assignment nama sederhana diserap menjadi operand instruksi induknya dan diberi status `irl_expression_state = 2`. Mulai B27, target indeks diturunkan khusus sebagai ekspresi larik, ekspresi indeks, ekspresi nilai, lalu `INDEX_SET`; node lvalue indeks ditandai statis.

## API hasil

- `irl_turunkan()` mengembalikan `1` setelah Reader, Graph, dan Verifier berhasil serta seluruh statement berhasil diturunkan; selain itu `0`.
- `irl_galat` memuat diagnostik terakhir.
- `irl_selesai` bernilai `1` jika lowering selesai.
- `irl_instruction_count` jumlah instruksi.
- `irl_instruction_capacity` kapasitas tabel instruksi.
- `irl_instructions` tabel tujuh slot per instruksi.
- `irl_statement_instruction_offsets[i]` dan `irl_statement_instruction_counts[i]` memetakan statement ke rentang instruksinya.
- `irl_expression_state[i]`: `1` berarti node menghasilkan instruksi; `2` berarti node merupakan bagian dari target statis yang diserap ke instruksi induk.
- `irl_expression_last_instruction[i]` menyimpan indeks instruksi terakhir yang dihasilkan node, atau `-1` untuk operand statis.
- `irl_stack_height` tinggi stack akhir dan harus `0`; `irl_max_stack` tinggi maksimum selama lowering.

## Kelompok opcode VIR-0

- Nilai: `PUSH_NUMBER`, `PUSH_TEXT`, `PUSH_BOOL`, `LOAD_NAME`.
- Unary/binary: `NEGATE`, `BOOL_NOT`, `ADD`, `SUB`, `MUL`, `DIV`, `MOD`, `CMP_*`, `AND`, `OR`, `BIT_*`, `SHIFT_*`.
- Akses dan koleksi: `INDEX_GET`, `MEMBER_GET`, `MAKE_ARRAY`, `MAKE_RANGE`.
- Panggilan: `CALL_NAME`, `CALL_BUILTIN`, `CALL_VALUE`.
- Variabel: `DECLARE_VAR`, `DECLARE_CONST`, `DECLARE_SHARED`, `DECLARE_TYPED`, `STORE_NAME`.
- Objek: `OBJECT_BEGIN`, `OBJECT_FIELD`, `OBJECT_END`, `DEFINE_OBJECT`.
- Pernyataan: `PROGRAM_BEGIN`, `PRINT`, `POP`, `RETURN`, `RETURN_VOID`, `THROW`, `THROW_DEFAULT`, `BREAK`, `CONTINUE`, `NOP`, `HALT`.
- Marker terstruktur: `IF_TEST`, `ELSE_IF_TEST`, `ELSE_MARK`, `WHILE_TEST`, `RANGE_LOOP`, `FUNCTION_BEGIN`, `FUNCTION_DECLARE`, `TRY_BEGIN`, `CATCH_BEGIN`, `SWITCH_BEGIN`.

Opcode comparison mempertahankan operasi seed yang tersedia; B16 tidak melakukan penyusunan ulang operand. Pemanggilan bernama memuat jumlah argumen di `immediate`. `CALL_VALUE` mengonsumsi target dan argumen dari stack. `OBJECT_BEGIN`/`OBJECT_FIELD`/`OBJECT_END` adalah marker builder objek; stack operand hanya menghitung nilai field, bukan kedalaman builder terpisah.

## Pemeriksaan integritas

Lowerer memeriksa:

1. Reader berhasil dan Verifier B15 lulus.
2. Semua expression berada dalam forest Graph B13 yang valid.
3. Semua node expression diturunkan atau dicatat sebagai operand statis.
4. Setiap statement mempunyai rentang instruksi.
5. Tidak ada stack underflow.
6. Stack kembali ke tinggi semula pada batas setiap statement dan kosong setelah `HALT`.
7. Hasil lowering deterministik untuk input yang sama.

Kapasitas instruksi dibatasi oleh formula alokasi `3 * expression_count + 2 * statement_count + 8`.

## Batas yang disengaja

- VIR-0 adalah instruction stream seed, bukan bytecode final, `.uobj`, atau executable.
- Marker `IF_TEST`, `ELSE_IF_TEST`, `ELSE_MARK`, `WHILE_TEST`, `RANGE_LOOP`, fungsi, exception, dan switch belum diubah menjadi jump offset/basic block.
- Seed parser sekarang belum menyimpan selector atau label case pada `pilih`; `SWITCH_BEGIN` menandai `selector-absent-in-seed-ast` dan tidak membawa selector.
- Pada B16–B26 assignment indeks ditolak. Sejak B27, assignment indeks larik diturunkan menjadi `INDEX_SET`; assignment properti objek tetap ditolak. `INDEX_SET` mengonsumsi tiga nilai stack dan memiliki stack delta `-3`.
- Nama parameter fungsi tidak ada pada tabel `.uir` seed; `FUNCTION_BEGIN` hanya membawa nama fungsi dan jumlah parameter.
- Tidak ada VM VIR-0, bytecode verifier, register allocator, register VM, code generation, atau self-hosting.

## Pengujian

`pengujian-unicorn26-bootstrap.16/ir-lower-tests.un` menguji keadaan sebelum Reader, Writer/Reader/Verifier, lowering literal dan operator, deklarasi, pemanggilan, larik, objek, marker control-flow, stack, rentang statement, cakupan expression, determinisme, serta lowering assignment indeks menjadi `INDEX_SET` sejak B27.
