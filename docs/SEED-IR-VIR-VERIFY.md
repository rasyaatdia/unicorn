# VIR-0 Verifier — Bootstrap 17

## Tujuan

`bibit/ir_vir_verify.un` menambahkan pemeriksa independen setelah Bootstrap 16 menghasilkan Virtual Instruction Stream VIR-0. Pass ini membaca tabel lowerer dan AST Reader; ia tidak menulis ulang instruction stream, AST, atau dokumen `.uir`.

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
#masukan "bibit/ir_vir_verify.un"
```

## API

- `irvv_verifikasi()` mengembalikan `1` jika seluruh stream lolos, selain itu `0`.
- `irvv_galat` berisi diagnostik kegagalan terakhir.
- `irvv_selesai` bernilai `1` setelah pemeriksaan berhasil.
- `irvv_instruction_checked` menghitung record instruksi yang diperiksa, termasuk `HALT`.
- `irvv_statement_checked` menghitung statement yang rentang instruksinya tervalidasi.
- `irvv_opcode_checked` menghitung opcode yang diperiksa.
- `irvv_max_stack_checked` menyimpan maksimum stack hasil rekonstruksi verifier.

## Kontrak yang diverifikasi

1. Lowerer B16 dan Reader harus berada pada keadaan berhasil.
2. Jumlah instruksi harus positif dan tidak melewati kapasitas VIR-0.
3. Setiap opcode harus berada di daftar VIR-0 dan memiliki kontrak perubahan stack.
4. Immediate tidak boleh negatif; referensi expression dan statement harus berada dalam rentang AST.
5. Expression yang dirujuk harus tercatat sebagai hasil lowering atau operand statis.
6. Token sumber setiap instruksi harus sama dengan token awal statement pemiliknya.
7. `HALT` wajib tepat satu, berada di akhir, tidak merujuk statement/expression, dan memakai token batas modul.
8. Metadata stack setelah instruksi harus sama dengan hasil rekonstruksi delta opcode. Stack harus seimbang pada setiap batas statement dan kosong di akhir.
9. Maksimum stack hasil rekonstruksi harus sama dengan metadata lowerer.
10. Setiap statement harus memiliki satu rentang instruksi kontigu yang cocok dengan seluruh ID statement pada rentang tersebut.
11. Operand nama untuk opcode yang memerlukannya tidak boleh kosong; jumlah argumen tidak boleh melebihi batas metadata AST yang tersedia.

## Batas

- Ini adalah verifier struktural VIR-0 seed, bukan bytecode verifier produksi.
- Belum memeriksa tipe operand, validitas target jump, dominator, basic block, exception region, ABI, atau keamanan eksekusi VM.
- Tidak membuat basic block atau jump offset. Marker control-flow B16 tetap marker terstruktur.
- Tidak menjalankan VIR-0 dan tidak menggantikan format `.uobj` produksi.
- Compiler dan VM bootstrap masih memakai Go; proyek belum self-hosting.

## Pengujian

`pengujian-unicorn26-bootstrap.17/ir-vir-verify-tests.un` memeriksa keadaan sebelum lowering, fixture Writer/Reader, penerimaan stream sah, cakupan instruksi/statement, opcode dan HALT, serta penolakan opcode, referensi, source token, stack, immediate, operand, rentang, status expression, dan HALT rusak. Tes juga membandingkan pemanggilan berulang dan memastikan verifier tidak memutasi stream.
