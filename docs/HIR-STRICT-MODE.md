# Strict HIR mode

Feature `strict-hir` di `vie-compiler` memilih implementasi `compile()` yang hanya memakai AST sebagai hasil parser/lowering input. Jalurnya membangun signature untuk lowering, menjalankan HIR verifier dan Perify HIR, menjalankan constant-fold pass langsung pada HIR, lalu LLVM HIR codegen/native build. Tidak memanggil `check_block`, AST `perify::analyze`, `hir::to_ast`, `verify_ir`, optimizer AST-adapter, atau `llvm_ir_ast`.

Verifikasi yang dijalankan:

```sh
cargo check -p vie-compiler --no-default-features --features strict-hir
cargo test -p vie-compiler --no-default-features --features strict-hir --test hir_production_no_ast
```

Target test mem-parse source `.un`, compile melalui HIR, menghasilkan LLVM dan executable native, lalu memeriksa stdout `42`. Audit grep produksi:

```sh
python3 tests/differential/audit_strict_hir.py
grep -nE 'check_block|perify::analyze\(|hir::to_ast|verify_ir\(|optimize\(|llvm_ir_ast' crates/vie-compiler/src/lib.rs
```

Hasil perlu diklasifikasikan per fungsi; `compile` default/compatibility dan AST backend masih ada untuk mode default/reference. Batas penting: strict feature mengecualikan AST semantic checker, AST Perify entry/CFG builder, dan shadow comparator melalui cfg, tetapi shared CFG solver, frontend AST input, serta AST compatibility codegen masih dikompilasi. Source audit memastikan tidak ada edge tersebut pada compile→Perify HIR→LLVM strict path; ini bukan bukti object-file menyeluruh. Karena itu test ini membuktikan jalur native HIR yang terpilih, bukan pemisahan modul penuh atau promosi produksi.

Strict package suite also runs with:

```sh
cargo test --workspace --no-default-features --features strict-hir
```

It passes on the recorded host. AST-only differential/pipeline test modules are cfg-excluded in this mode; the default workspace suite runs those separately. Strict result therefore establishes that the opt-in HIR route builds/tests without AST analysis code paths, not that HIR/AST equivalence was tested under the strict feature.
