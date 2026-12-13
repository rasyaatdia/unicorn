# Self-hosting readiness

> **Snapshot historis, disupersede 2026-12-13:** Tabel dan rencana berikut mencatat readiness sebelum compiler source `.un` dan bootstrap Stage 1→2→3 tersedia. Bootstrap dasar kini terbukti dengan IR Stage 2/3 identik. CLI produksi/jalur compiler normal masih Rust, Stage 1 masih dibangun oleh Rust, dan self-hosting penuh belum selesai. Lihat [`UNICORN-SELF-HOSTING-ROADMAP.md`](UNICORN-SELF-HOSTING-ROADMAP.md) untuk status dan prosedur terkini.

Status: **NOT READY; inventori awal**.

| Kebutuhan compiler | Status saat ini |
|---|---|
| Function, parameter, scalar types, branching, loops, return | Tersedia dan sebagian diuji pada Rust compiler/runtime. |
| Module/import metadata | Syntax/HIR memuat metadata; resolusi proyek lokal diuji di build crate. |
| Struct/data declarations | Belum ada model source type/grammar yang dibuktikan. |
| Ownership/borrowing | Perify subset tersedia; oracle bounded; belum siap untuk compiler besar. |
| Error handling | Diagnostic compiler ada; mekanisme error/Result di source Unicorn belum dinilai setara. |
| Collections dan string runtime | String literal ada; koleksi umum belum terinventaris sebagai fitur bahasa. |
| File I/O source/runtime | Belum ada API source yang dibuktikan. |
| LLVM backend/native executable | Tersedia; HIR strict smoke native lulus untuk program kecil. |
| CLI/build | Snapshot lama: CLI Rust bootstrap ada; sejak itu compiler source Unicorn telah lulus bootstrap dasar Stage 1→2→3. CLI produksi `vie` masih Rust. |

Bootstrap rencana: (1) Rust bootstrap membangun compiler versi U0; (2) U0 membangun source compiler Unicorn menjadi U1; (3) U1 membangun source yang sama menjadi U2; (4) bandingkan normalized HIR/LLVM, test suite, dan hash deterministik output U1/U2; (5) ulangi tahap untuk konsistensi. Rust bootstrap tetap dipertahankan selama milestone berikutnya. Blocker pertama adalah bahasa/runtime source belum menyediakan struct, collection, file I/O, dan jalur build self-source.
