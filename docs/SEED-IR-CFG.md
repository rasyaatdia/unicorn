# VIR-0 Control Flow Graph — Bootstrap 18

## Tujuan

`bibit/ir_cfg.un` membangun control-flow graph (CFG) setelah VIR-0 melewati lowerer B16 dan verifier B17. Pass ini menghubungkan rentang instruksi yang sudah diverifikasi menjadi basic block dan edge dengan target berupa ID basic block.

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
```

## API dan layout data

- `ir18_bangun()` mengembalikan `1` jika CFG berhasil dibangun dan diverifikasi secara struktural.
- `ir18_galat` memuat diagnostik kegagalan terakhir.
- `ir18_selesai` bernilai `1` setelah pass berhasil.
- `ir18_blocks` adalah tabel flat dengan stride 4: `[statement_id, instruction_offset, instruction_count, statement_kind]`.
- `ir18_edges` adalah tabel flat dengan stride 3: `[from_block, to_block, edge_kind]`.
- `ir18_block_first_edges` dan `ir18_block_edge_counts` menunjuk rentang edge per block.
- `ir18_entry_block` dan `ir18_exit_block` adalah block sintetis tanpa rentang instruksi.
- `ir18_cari_edge(from, kind)` mengembalikan target pertama untuk jenis edge tersebut, atau `-1` jika tidak ditemukan.
- `ir18_reachable[block_id]` bernilai `1` jika block dapat dicapai dari `ENTRY`; builder menolak CFG dengan statement atau `EXIT` yang tidak terjangkau.

ID block untuk statement sama dengan indeks statement AST. Block `ENTRY` adalah `statement_count`; block `EXIT` adalah `statement_count + 1`. Tiap statement menjadi satu block pada tahap bootstrap ini. Rentang instruksi merujuk langsung ke rentang yang dibuat oleh B16 dan diperiksa B17.

## Jenis edge

- `ENTRY`: masuk dari block sintetis entry.
- `FALLTHROUGH`: aliran sekuensial biasa.
- `TRUE` / `FALSE`: cabang `jika` dan `lainnya_jika`.
- `ELSE`: masuk ke badan `lainnya`.
- `LOOP_TRUE` / `LOOP_FALSE`: masuk ke badan atau keluar dari `selama` / `ulang`.
- `BREAK`: menuju statement sesudah loop terdekat.
- `CONTINUE`: kembali menuju header loop terdekat.
- `EXIT`: terminasi `kembalikan` atau `gagal` pada model modul seed ini.

Rantai `jika` / `lainnya_jika` / `lainnya` ditelusuri melalui urutan saudara AST. Dua `jika` mandiri yang berurutan tetap merupakan rantai terpisah. Penyelesaian setelah cabang mempertahankan konteks induk, termasuk loop atau cabang bersarang.

## Batas implementasi CFG-0

- Satu statement per basic block; coalescing beberapa statement menjadi block lebih besar belum dilakukan.
- Target edge adalah ID block, bukan offset bytecode.
- Verifier CFG memeriksa semua endpoint edge, pemetaan rentang instruksi, dan keterjangkauan seluruh statement serta `EXIT` dari `ENTRY`.
- Belum ada instruksi `JUMP` / `JUMP_IF_FALSE`, relocation, bytecode final, dominator, SSA, liveness, atau VM VIR-0.
- `fungsi`, `bakal`, `coba`, `tangkap`, dan `pilih` ditolak eksplisit agar tidak dipetakan sebagai aliran linear yang salah. Konstruk tersebut perlu region/control-flow model tersendiri pada tahap berikutnya.
- `jika`, `lainnya_jika`, `lainnya`, `selama`, `ulang`, `berhenti`, `lanjut`, statement biasa, dan block entry/exit didukung dalam CFG-0.
- Pass ini tidak memutasi AST, VIR-0, maupun dokumen `.uir`.
- Compiler bootstrap masih memakai Go; proyek belum self-hosting.
