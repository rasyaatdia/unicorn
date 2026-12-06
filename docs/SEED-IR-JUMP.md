# CFIR-0 Jump Resolution — Bootstrap 19

## Tujuan

`bibit/ir_jump.un` membangun control-flow instruction stream CFIR-0 dari VIR-0 yang telah lolos verifikasi B17 dan CFG-0 yang telah lolos verifikasi B18. Pass ini mengubah edge CFG menjadi terminator eksplisit, menyusun block dalam urutan fisik yang deterministik, lalu menyelesaikan relocation menjadi indeks instruksi CFIR.

CFIR-0 adalah hasil antara seed compiler. Ia bukan `.uobj`, bukan bytecode final, bukan executable, dan belum dijalankan VM.

## Urutan modul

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
#masukan "bibit/ir_cfg.un"
#masukan "bibit/ir_jump.un"
```

## API

- `ir19_bangun()` membangun CFIR-0 dan menjalankan verifier.
- `ir19_verifikasi()` memeriksa layout block, branch, target offset, relocation, serta terminator.
- `ir19_galat` menyimpan diagnostik kegagalan terakhir.
- `ir19_selesai` bernilai `1` setelah build dan verifikasi sukses.

## Layout data

`ir19_instructions` adalah tabel flat stride 9:

`[opcode, operand, immediate, source_block, target_block, target_offset, source_vir_index, source_token, stack_after]`

`ir19_block_offsets[block_id]` menyimpan indeks instruksi awal block di CFIR-0. `ir19_block_instruction_counts[block_id]` menyimpan jumlah instruksi output untuk block tersebut.

`ir19_relocations` adalah tabel flat stride 4:

`[instruction_index, target_block, resolved_target_offset, edge_kind]`

Target awal relocation berupa ID block CFG. Setelah resolusi, `target_offset` pada instruksi branch dan `resolved_target_offset` pada relocation menunjuk indeks awal target block di CFIR-0.

Urutan fisik deterministik: block `ENTRY`, statement block menurut ID statement, lalu block `EXIT`. Karena itu `ENTRY` memiliki offset `0` dan `EXIT` berisi `HALT` terakhir.

## Terminator

- Statement biasa dan `program`: `JUMP` untuk edge `FALLTHROUGH`.
- `jika` / `lainnya_jika`: `JUMP_IF_FALSE` ke edge `FALSE`, diikuti `JUMP` ke edge `TRUE`.
- `lainnya`: `JUMP` ke edge `ELSE`.
- `selama`: `JUMP_IF_FALSE` ke edge `LOOP_FALSE`, diikuti `JUMP` ke edge `LOOP_TRUE`.
- `ulang`: `ITER_NEXT` ke edge `LOOP_FALSE`, diikuti `JUMP` ke edge `LOOP_TRUE`.
- `berhenti` dan `lanjut`: `JUMP` ke edge `BREAK` atau `CONTINUE`.
- `kembalikan` / `gagal`: instruksi `RETURN`/`THROW` dari VIR dipertahankan sebagai terminator.
- `ENTRY`: `JUMP` ke root pertama; `EXIT`: `HALT`.

`ITER_NEXT` adalah opcode kontrol sementara untuk model loop rentang dan belum memiliki implementasi VM. Instruksi jump juga belum menggunakan byte offset, encoding bytecode, atau alamat mesin; nilainya adalah indeks instruksi CFIR.

## Validasi dan batas

Verifier memastikan block menempati layout kontigu, ENTRY/EXIT berada di posisi kanonis, ada tepat satu HALT pada akhir stream, setiap branch memiliki target block/offset yang valid, seluruh relocation konsisten, serta setiap statement mempunyai terminator yang sesuai. Pengujian juga merusak relocation untuk memastikan verifier menolak metadata yang salah.

Pass tidak memutasi AST Reader, VIR-0, CFG-0, maupun dokumen `.uir`. `fungsi`, `bakal`, `coba`, `tangkap`, dan `pilih` tetap berada di luar model CFG seed yang didukung. Belum ada VM VIR/CFIR, bytecode final, basic-block coalescing, dominator, SSA, register allocation, machine-code emission, atau self-hosting.

Selain mencocokkan indeks instruksi dan offset block, verifier memastikan operand branch sama dengan jenis relocation dan setiap pasangan `(source_block, edge_kind, target_block)` benar-benar tercatat pada CFG-0. Dengan demikian, target yang valid secara numerik tetapi bukan edge milik sumbernya tetap ditolak.
