# Unicorn — Compiler Recovery & Struct Integration Checkpoint

Tanggal: 2026-12-11

## Ringkasan

Checkpoint ini melanjutkan source audit sebelumnya dan menerapkan perbaikan terhadap error aktual yang dilaporkan dari Termux. Perubahan mengatasi akar compile errors yang ditunjukkan, menambahkan jalur AST struct field assignment, memperluas regression tests, dan memperbarui status dokumentasi. **Rust build belum dijalankan ulang setelah perubahan** karena lingkungan pengerjaan ini tidak mempunyai `cargo`, `rustc`, atau `rustfmt`.

## Perbaikan pada compile errors

1. `crates/vie-compiler/src/llvm_hir.rs`: menghapus import `Type` kedua dari `vie_syntax`; module menggunakan `crate::Type`.
2. `crates/vie-compiler/src/llvm_hir.rs` dan `crates/vie-compiler/src/lib.rs`: kedua match operator LLVM memakai tipe tuple eksplisit `(&str, String)`; operand literal string disimpan sebagai `String` supaya konsisten dengan `llty()`.
3. `crates/vie-compiler/src/lib.rs`: import `HashSet` tidak lagi dikunci dengan `cfg(not(feature = "strict-hir"))`, karena validasi deklarasi struct memakainya pada mode strict juga.
4. `crates/vie-compiler/src/lib.rs`: AST statement backend menangani `Stmt::AssignField` tanpa wildcard atau `todo!()`. Mutability root, path field, tipe leaf, serta update nested aggregate divalidasi. Codegen menggunakan `extractvalue`/`insertvalue` untuk menulis agregat kembali.

## Jalur struct yang ditinjau

- Grammar/AST telah memiliki `struktur`, named initializer, `Expr::Field`, dan `Stmt::AssignField`.
- Registrasi struct dan validasi duplicate fields/type references sudah tersedia.
- HIR lowering mengubah nama field menjadi indeks proyeksi; HIR verifier memeriksa root mutability dan tipe hasil proyeksi.
- HIR LLVM backend sebelumnya telah menghasilkan aggregate struct, named construction, field read, dan nested field write.
- AST LLVM backend sekarang juga memiliki tipe LLVM named struct, named construction, field read, dan nested field write.
- Constant folding HIR sekarang menelusuri nilai initializer, field expression, dan RHS field assignment.

## Batas semantik yang belum selesai

Perify production belum projection-aware. `HirStmtKind::AssignField` dan AST `Stmt::AssignField` masih direduksi menjadi write pada binding akar. Itu konservatif untuk mendeteksi konflik dengan borrow terhadap root, tetapi belum membuktikan disjointness sibling fields. Borrow pada field dan partial move field belum didukung. Saat ini `vlih` field ditolak eksplisit oleh HIR Perify dengan `VUE-PERIFY-003`; jangan menyebut partial move sebagai implemented.

Field `teks` juga tetap diblokir oleh validasi struct sampai runtime ownership dan cleanup agregat tersedia.

## Regression tests ditambahkan

- `crates/vie-compiler/tests/ast_struct_codegen.rs`: AST codegen dan native execution dengan dua struct bersarang, named initializer, akses field bertingkat, serta mutasi field.
- `crates/vie-compiler/tests/hir_production_no_ast.rs`: named initializer out-of-order; penolakan assignment ke binding immutable; field tidak valid; tipe RHS tidak cocok; konflik write field dengan shared borrow root; dan test negatif eksplisit untuk partial field move yang belum didukung.

Test di atas baru **IMPLEMENTED**, belum **VERIFIED** oleh Cargo.

## Hasil pemeriksaan yang benar-benar dijalankan

| Pemeriksaan | Hasil |
|---|---|
| `tests/differential/validate.py` | PASS — 997 kasus unik; P2.6 mutation 18/18 |
| `tests/differential/validate_contract.py` | PASS — local enforcement; tidak ada GitHub Actions workflow |
| `tests/differential/validate_mega_contract.py` | PASS — 45 fitur, 997 kasus, 45 mutan, 6 gate |
| `tests/differential/validate_xfail.py` | PASS — XFAIL=0, XPASS=0 |
| `tests/differential/audit_strict_hir.py` | PASS — strict HIR source call-path audit |
| `bash -n tests/runtime/run_native_abi.sh` | PASS |
| Clang host fixture nested aggregate IR | PASS — `insertvalue`/`extractvalue` fixture linked and ran; output `3, 42, 9, 7` |

Fixture Clang tersebut adalah verifikasi sintaks/semantik LLVM aggregate secara terpisah; bukan bukti bahwa Rust compiler menghasilkan IR itu.

## Gate yang masih menunggu Termux

Jalankan dari root workspace setelah mengganti source dengan checkpoint ini:

```sh
cargo fmt --all -- --check
cargo test --workspace
cargo test --workspace --no-default-features --features strict-hir
cargo clippy --workspace --all-targets -- -D warnings
```

Lalu jalankan test native ABI, AST struct integration, strict-HIR integration, dan Perify mutation/oracle suite. Jangan mengurangi denominator dan jangan menghapus bukti lama.

## Status

- Compile error fixes: **IMPLEMENTED**, belum **VERIFIED**.
- AST struct codegen: **IMPLEMENTED**, native test menunggu Cargo.
- HIR struct codegen/verifier: **IMPLEMENTED** untuk subset yang diuji historis dan regression baru, belum diuji ulang pasca-patch.
- Perify projection: **PARTIAL**.
- Partial field move: **BLOCKED**.
- Aggregate text cleanup: **BLOCKED**.
- Rust workspace quality gates: **BLOCKED** oleh toolchain yang tidak tersedia di lingkungan audit ini.
