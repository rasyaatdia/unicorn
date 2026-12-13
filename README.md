# Unicorn

Unicorn adalah bahasa pemrograman native AOT yang sedang dibangun. Bootstrap compiler di Rust saat ini membangun Stage 1; source compiler Unicorn kemudian membangun Stage 2 dan Stage 3, dengan LLVM IR Stage 2 dan Stage 3 identik pada reproduksi yang tercatat. Ini membuktikan bootstrap self-hosting dasar, bukan self-hosting penuh: CLI produksi `vie` dan jalur compiler normal masih Rust, dan bootstrap awal masih menggunakan Rust. `clang` dipakai sebagai backend LLVM/linker sistem; source `.un` tidak diterjemahkan ke C. Nama workspace dan CLI `vie` adalah nama historis sementara sambil menunggu kontrak CLI RFC.

## Susunan workspace

- `crates/vie-syntax/` — lexer, token, AST, dan parser.
- `crates/vie-compiler/` — analisis semantik/tipe, Perify pada AST, HIR bertipe dan verifier, optimasi konstan HIR, codegen LLVM langsung dari HIR, backend AST pembanding sementara, dan driver native.
- `crates/vie-runtime/` — runtime C ABI berbahasa Rust: allocator/free, owned UTF-8 buffer, stdin, file, stdout/stderr, environment, dan path; belum ditautkan otomatis ke executable compiler.
- `crates/vie-stdlib/` — registry kontrak intrinsik `mtk.tambah/kurang` yang dilowerkan ke native code.
- `crates/vie-build/` — build system untuk manifest `.vie`, import graph, dan cache paket.
- `crates/vie-package/` — metadata `.vmd`, resolver, lockfile, SHA-256, local registry, dan cache VPM.
- `toolchain/vie/` — CLI compiler `vie`.
- `toolchain/vpm/` — CLI package manager `vpm`.
- `toolchain/uis/` — CLI installer/update system `uis`.
- `contoh/` — program `.un` dan proyek `.vie` contoh.
- `docs/` — audit blueprint, status, dan keputusan teknis.
- `sampah/` — hanya untuk berkas sementara yang memang perlu disimpan.

## Menjalankan compiler

Dari folder `Unicorn/` (perlu Rust/Cargo dan Clang):

```sh
cargo run -p vie -- new aplikasi
cargo run -p vie -- build aplikasi
cargo run -p vie -- run aplikasi
cargo run -p vie -- clean aplikasi
cargo run -p vie -- fmt contoh/halo.un
cargo run -p vie -- doc contoh/halo.un
cargo run -p vie -- check contoh/halo.un
cargo run -p vie -- build contoh/halo.un -o target/halo
./target/halo
cargo test --workspace
```

Loader proyek memuat `masukan` lokal secara rekursif di bawah folder source; contoh ada di `contoh/modul/`. Compiler bootstrap memakai lexer/parser Rust, analisis semantik, Perify, lowering ke HIR bertipe, verifier, optimasi, lalu codegen LLVM langsung dari HIR untuk menghasilkan executable native host. Tipe scalar meliputi `i32/i64/f64/bool/teks/karakter`; source juga sudah memiliki subset `struktur` dengan named initializer, field access/assignment, nested access, dan operasi aggregate di LLVM HIR. Backend AST pembanding juga menangani konstruksi dan mutasi field. Dukungan struktur belum lengkap: Perify masih memodelkan field access/write secara konservatif sebagai akses binding akar, partial move dan borrow field belum tersedia, serta ownership/cleanup untuk field `teks` belum tersedia. `strict-hir` adalah jalur opt-in; `compile()` default masih memakai keputusan semantic/Perify AST. Backend AST lama tetap dipertahankan sebagai pembanding sampai gate promosi HIR terpenuhi. Rincian ada di `docs/HIR.md` dan `docs/HIR-LLVM-MATRIX.md`. Tidak ada VM atau interpreter Unicorn. Target akhir adalah menghilangkan Rust dari jalur build normal setelah self-hosting terverifikasi.

## Status

Pipeline dasar memiliki bukti menghasilkan dan menjalankan executable Android/AArch64 pada host pengembangan; itu bukan bukti dukungan platform lain. Perify menangani subset peminjaman bersama (`vpin`), eksklusif (`vpinm`), move (`vlih`), akhir borrow (`vakh`), konflik, reborrow, dan use-after-move. Lifetime/region penuh, partial move pada aggregate, dan nested projection Perify masih belum lengkap. VPM dan UIS sudah memiliki implementasi local-first, namun registry/distribusi remote dan multi-platform belum terverifikasi. Runtime C ABI tersedia, tetapi API source-level `vin`, `vfin`, `vfout`, dan `vferr` belum seluruhnya terhubung; `vout`/`verr` masih memiliki lowering langsung ke libc. Enum, tuple, array, dynamic collection, generic types, dan self-hosting penuh belum tersedia sebagai pipeline produksi lengkap. Lihat `docs/STATUS.md`, `docs/BLUEPRINT_AUDIT.md`, dan `docs/AUDIT-ARSIP-2026-12-11.md` untuk membedakan status terkini dari snapshot historis.

## Target dan scaffold

`cargo run -p vie -- init nama_proyek` adalah alias `new` dan membuat manifest serta `src/main.un`. `cargo run -p vie -- target` melaporkan target host yang dideteksi dari Clang; output ini tidak menjanjikan cross-compilation. `vie doc` menghasilkan Markdown dari signature, struktur, dan field modul yang telah lolos pemeriksaan compiler, ke stdout. `vie fmt source.un --write` atau `vie fmt proyek --write` menulis formatting kanonik; default satu-file `vie fmt source.un` mengeluarkan hasil ke stdout. Mode proyek mem-parse semua source lebih dulu sebelum menulis file. `vie test` menemukan dan menjalankan executable test di `tests/**/*.un`; assertion `pastikan(bool)` tersedia untuk subset yang diuji. `vie lint` memeriksa parse, format kanonik, dan semantic compile entry graph.
