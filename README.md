# Unicorn

Unicorn adalah bahasa pemrograman native AOT yang sedang dibangun. Implementasi bootstrap toolchain saat ini ditulis dalam Rust; Rust dipertahankan sampai self-hosting dan build reproducible dibuktikan. `clang` dipakai sebagai backend LLVM/linker sistem; source `.un` tidak diterjemahkan ke C. Nama workspace dan CLI `vie` adalah nama historis sementara sambil menunggu kontrak CLI RFC.

## Susunan workspace

- `crates/vie-syntax/` — lexer, token, AST, dan parser.
- `crates/vie-compiler/` — analisis semantik/tipe, Perify pada AST, HIR bertipe dan verifier, optimasi konstan HIR, codegen LLVM langsung dari HIR, backend AST pembanding sementara, dan driver native.
- `crates/vie-runtime/` — allocator dan abort ABI runtime native berbahasa Rust; belum ditautkan otomatis ke executable hasil compiler.
- `crates/vie-stdlib/` — registry kontrak intrinsik `mtk.tambah/kurang` yang dilowerkan ke native code.
- `crates/vie-build/` — VBM awal untuk manifest `.vie` dan host output.
- `toolchain/vie/` — CLI `vie`.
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

Loader proyek memuat `masukan` lokal secara rekursif di bawah folder source; contoh ada di `contoh/modul/`. Compiler Unicorn tahap bootstrap memakai lexer/parser Rust, pemeriksaan tipe skalar `i32/i64/f64/bool/teks/karakter` dan Perify subset pada AST, lowering ke HIR bertipe dengan verifier, lalu optimasi konstan dan codegen LLVM langsung dari HIR menghasilkan executable native host. Backend AST lama masih tersedia sebagai pembanding differential sementara. Rincian ada di `docs/HIR.md` dan `docs/HIR-LLVM-MATRIX.md`. Tidak ada VM atau interpreter Unicorn. Target akhir adalah menghilangkan Rust dari jalur build normal setelah self-hosting terverifikasi.

## Status

Pipeline dasar telah menghasilkan dan menjalankan executable ARM64 pada host pengembangan. Ini belum merupakan seluruh bahasa atau ekosistem blueprint. Perify memeriksa peminjaman bersama (`vpin`), peminjaman eksklusif (`vpinm`), pemindahan kepemilikan (`vlih`), pengakhiran peminjaman (`vakh`), konflik peminjaman, peminjaman ulang, dan penggunaan setelah pemindahan pada subset compiler yang diuji. Sintaks lama tetap diterima sebagai alias sementara. Grammar masa hidup (`vum`), FFI, keamanan utas, pustaka lengkap, pengelola paket, kompilasi silang, serta self-hosting belum tersedia. Lihat `docs/STATUS.md` dan `docs/BLUEPRINT_AUDIT.md`.

## Target dan scaffold

`cargo run -p vie -- init nama_proyek` adalah alias `new` dan membuat manifest serta `src/main.un`. `cargo run -p vie -- target` melaporkan target host yang dideteksi dari Clang; output ini tidak menjanjikan cross-compilation. `vie doc` menghasilkan Markdown dari signature modul yang telah lolos pemeriksaan compiler, ke stdout. `vie fmt source.un --write` atau `vie fmt proyek --write` menulis formatting kanonik; default satu-file `vie fmt source.un` mengeluarkan hasil ke stdout. Mode proyek mem-parse semua source lebih dulu sebelum menulis file. `vie test` menemukan dan menjalankan executable test di `tests/**/*.un`; assertion syntax belum tersedia. `vie lint` memeriksa parse, format kanonik, dan semantic compile entry graph.
