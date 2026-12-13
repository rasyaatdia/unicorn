# Unicorn Phase 3E — Complete Struct Reference System

**Status: PASS.** Sistem reference pada Struct kini mendukung multiple reference fields, nested Struct references, Struct ber-reference pada signature dan return fungsi (dengan bukti asal parameter), reassignment serta reinitialization termasuk di dalam branch dan loop, analisis Perify CFG untuk AST dan strict-HIR secara konsisten, serta eksekusi native LLVM.

## 1. Fitur yang Diimplementasikan

1. **Multiple Reference Fields**:
   - Satu `Struct` dapat menyimpan lebih dari satu field `rujukan<T>` dan/atau `rujukan_eksklusif<T>` (serta kombinasi keduanya).
   - Setiap field dipetakan ke `(field_path, LoanId)` independen di `ControlFlowGraph::holder_loans`, sehingga akses field yang berbeda tidak saling memblokir, sementara konflik borrow pada owner yang sama (mis. `vpinm x` dan `vpin x` pada dua field) tetap ditolak oleh Perify.
2. **Nested Struct References**:
   - `Struct` yang memiliki field bertipe `Struct` lain yang menyimpan reference didukung penuh secara rekursif melalui `reference::collect_stored_references`.
   - Provenance, `BindingId`, `Place` projection path, dan `LoanId` dilacak hingga field terdalam (`s.dalam.kiri`), termasuk pemindahan aggregate (`vlih l`) dan passing/returning antar fungsi.
3. **Function Signature dan Return**:
   - `Struct` yang menyimpan reference diizinkan sebagai parameter fungsi maupun hasil return fungsi (`validate_ast_struct_return_origins` dan `validate_hir_struct_return_origins`).
   - Fungsi yang mengembalikan `Struct` ber-reference wajib membuktikan bahwa seluruh field reference pada setiap jalur `return` berasal dari parameter (`ParamRef`), dengan join konservatif pada `If` dan `Loop`/`While` (`ParamRef` hanya bertahan bila seluruh jalur aman). Reference dari owner lokal ditolak dengan `VUE-REF-025`.
   - Pembuatan `Struct` dari parameter reference (`S { r: param }`) atau penerusan `Struct` parameter didukung melalui pelacakan `param_derived` di AST dan HIR Perify.
4. **Reassignment dan Reinitialization**:
   - Reassignment `s = S { ... }` atau `s1 = vlih s2` mengakhiri loan lama yang tidak lagi dipegang di tempat lain, memperbarui `holder_loans`, dan mengaktifkan loan baru sesuai scope binding.
   - `LoanFlow` melacak `definitely_held: BTreeSet<(BindingId, Vec<u32>)>` sehingga reassignment di dalam salah satu cabang `If` tetap mempertahankan bukti validitas field setelah CFG join, sementara owner lama tetap terkunci (`maybe_active`) pada jalur yang masih mungkin memegangnya (`VUE-LOAN-015`).
   - Reassignment outer `Struct` dengan reference ke owner lokal di inner scope (`owner_depth > holder_depth`) ditolak dengan `VUE-REF-025` untuk mencegah dangling reference.

## 2. Arsitektur Provenance dan Loan

- **`crates/vie-compiler/src/reference.rs`**: `collect_stored_references` dan `has_exclusive_stored_reference` menelusuri tipe `Struct` secara rekursif untuk mengumpulkan seluruh `StoredReferenceField { path, kind, referent }`.
- **`crates/vie-compiler/src/perify.rs` & `perify/hir.rs`**:
  - `ControlFlowGraph::holder_loans` menyimpan daftar `(Vec<u32>, LoanId)` per `BindingId` holder.
  - `LoanFlow` memodelkan `maybe_active`, `definitely_active`, dan `definitely_held` melalui fixed-point solver dan verifier CFG.
  - `analyze_hir_with_structs` dan `hir::build_cfg_with_structs` menerima daftar `StructDecl` HIR langsung tanpa adapter AST.
  - Penentuan `MovePlace` untuk argumen call yang menyimpan exclusive reference dibatasi khusus pada `Type::Struct(_)` agar peminjam `Type::Reference` langsung tetap mengikuti semantik reborrow/forward sebelumnya.
- **`crates/vie-compiler/src/hir.rs` & `lib.rs`**:
  - `hir::verify` memvalidasi tipe field reference secara rekursif (`validate_structs`), urutan `LoanId` konstruktor (`verify_construct_loans` -> `VUE-HIR-038`), dan asal parameter pada return `Struct` (`validate_hir_struct_return_origins` -> `VUE-REF-025`).
  - `llvm_hir.rs` dan backend AST men-codegen field reference sebagai `ptr` via `insertvalue`, `extractvalue`, `getelementptr`, `load`, dan `store` tanpa VM/interpreter.

## 3. Diagnostic yang Diperbarui

- `VUE-REF-025`: Return `Struct` ber-reference tanpa bukti asal parameter pada semua jalur, atau reassignment outer `Struct` menunjuk owner ber-scope lebih pendek (`owner_depth > holder_depth`).
- `VUE-HIR-038`: `LoanId` pada konstruktor `Struct` HIR tidak deterministik atau tidak berurutan.
- `VUE-LOAN-012` / `VUE-LOAN-013` / `VUE-LOAN-014` / `VUE-LOAN-015` / `VUE-LOAN-018` / `VUE-LOAN-020`: Penolakan konflik aliasing, write melalui shared field, move borrower, dan reborrow invalid pada AST maupun strict-HIR.

## 4. Validasi

Seluruh validasi berikut dijalankan setelah perubahan terakhir:

- `cargo fmt --all -- --check`: **lulus (exit code 0)**
- `cargo clippy --workspace --all-targets -- -D warnings`: **lulus tanpa warning (exit code 0)**
- `cargo test -p vie-compiler --test pipeline`: **63 passed; 0 failed**
- `cargo test -p vie-compiler perify::`: **50 passed; 0 failed**
- `cargo test -p vie-compiler --test ast_struct_codegen`: **0 passed; 0 failed**
- `cargo test -p vie-compiler --no-default-features --features strict-hir --test hir_production_no_ast`: **52 passed; 0 failed**
- `cargo test -p vie-compiler --no-default-features --features strict-hir`: **lulus seluruh unit & integration test strict-HIR**
- `cargo test --workspace`: **lulus seluruh crate workspace**

## 5. Batasan yang Masih Ada

- Nested `Type::Reference` langsung (`rujukan<rujukan<T>>`) dan referent `void` tetap ditolak (`VUE-REF-021`, `VUE-REF-020`).
- Assignment partial ke satu field struct bertipe `Struct` yang menyimpan reference (`outer.inner = ...` sebagai pengganti seluruh sub-struct) belum diperlakukan sebagai reassignment parsial `holder_loans`; whole-struct reassignment (`outer = ...`) dan write melalui exclusive reference field (`outer.inner.r = val`) didukung penuh.
