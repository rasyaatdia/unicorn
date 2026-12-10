# HIR Unicorn

HIR adalah representasi bertipe tingkat tinggi yang berbeda dari AST parser. HIR memberi setiap node identitas `NodeId`, setiap local identitas `BindingId`, menyimpan tipe ekspresi, dan mempertahankan span source yang disediakan AST. Blok HIR menjadi lingkup lexical; local direferensikan melalui ID binding, bukan pencarian nama saat backend.

## Alur compiler

```mermaid
flowchart LR
  S[Sumber Unicorn] --> L[Lexer dan parser]
  L --> A[AST]
  A --> SA[Semantic analysis dan pemeriksaan tipe]
  SA --> P[Perify pada AST]
  P --> H[Lowering AST ke HIR]
  H --> V[HIR verifier]
  V --> O[Optimasi konstan HIR]
  O --> CG[Codegen LLVM langsung dari HIR]
  CG --> LLVM[LLVM IR]
  LLVM --> N[Clang dan executable native]
  O -. baseline transisi .-> AD[Backend AST lama]
  AD -. pembanding .-> DIFF[Uji differential]
```

`vie-build` memuat berkas sumber/modul dan executable `vie` mengatur pipeline. `vie-syntax` menyediakan AST. `vie-compiler` menjalankan pemeriksaan semantic serta `perify::analyze`, menurunkan AST valid ke HIR, memverifikasi HIR, lalu membangkitkan LLVM IR dengan membaca HIR langsung. Generator AST lama tetap tersedia sebagai backend pembanding sementara. `vie-runtime` dan `vie-stdlib` menyediakan dukungan runtime serta intrinsik, bukan HIR.

## Cakupan

HIR memodelkan modul dan impor, fungsi, parameter, hasil fungsi, binding local, literal, local reference, unary/binary expression, function call, move/borrow, assignment, return, output, blok, cabang, loop, break/continue, pengakhiran peminjaman, dan panggilan intrinsik pustaka. `vpin`, `vpinm`, `vlih`, dan `vakh` tetap diperiksa Perify pada AST sebelum lowering. `vum` tetap istilah Masa Hidup, bukan grammar.

Verifier memeriksa keunikan identitas node/binding, referensi local di dalam lingkup, mutabilitas target assignment, tipe operand/hasil, kecocokan signature panggilan, return, kondisi cabang/perulangan, kedalaman loop, dan signature intrinsik. Galat HIR memakai kode `VUE-HIR-*`.

## Backend HIR dan pembanding AST

Codegen produksi (`llvm_ir`) membaca `HirModule`, `HirFunction`, dan `HirStmt`/`HirExpr` langsung. Storage lokal dan alias borrow dipetakan melalui `BindingId`. Backend AST lama tersedia melalui `llvm_ir_ast` dan `build_native_ast` untuk uji differential. `IrModule.functions` masih dipertahankan sebagai adapter AST terverifikasi untuk kompatibilitas API internal dan pembanding, tetapi tidak menjadi input generator HIR-native. Adapter belum dihapus.

Uji differential membangkitkan LLVM dari kedua backend, meminta Clang membangun keduanya, lalu membandingkan stdout, stderr, dan status proses. Cakupan pemetaan tercatat di `docs/HIR-LLVM-MATRIX.md`. Perify tetap dijalankan di AST sebelum lowering; algoritmanya tidak berubah.


## Constant folding HIR

Constant folding berjalan setelah pemeriksaan tipe dan Perify, sebelum verifier akhir/codegen. Folder mengevaluasi unary negasi integer dengan wrapping sesuai tipe `i32`/`i64`, negasi boolean, operasi aritmetika integer (pembagian/remainder hanya jika hasil terdefinisi), perbandingan integer, equality boolean, serta operasi `dan`/`atau` boolean. Pembagian dengan nol dan overflow division tidak dilipat sehingga perilakunya tetap ditentukan oleh backend. Operasi dilipat berdasarkan tipe HIR hasil, bukan lebar angka literal.

Regresi `hir_folds_boolean_unary_comparison_and_i64_arithmetic` memeriksa HIR hasil dan menjalankan executable native; `i32_constant_folding_wraps_at_32_bits` menjaga semantik wrapping i32. `hir_removes_statements_after_return_and_fully_terminating_if` memeriksa penghapusan statement mati dari HIR dan LLVM.


## `f64` bootstrap

`f64` adalah IEEE-754 binary64. Literal menerima desimal dan eksponen desimal finite; literal NaN/infinity tidak diterima. Operasi `+ - * / %`, negasi, kesetaraan, dan perbandingan dilowerkan ke LLVM `double` (`fadd`/`fsub`/`fmul`/`fdiv`/`frem`, `fcmp`). Perbandingan mengikuti aturan ordered LLVM kecuali `!=` yang unordered-not-equal: nilai NaN membandingkan false untuk equality/order dan true untuk inequality. Nilai dicetak melalui `%.17g` ke stdout/stderr. Tidak ada konversi implisit integer↔`f64`; operand numerik harus sama tipe. Constant folding floating belum diaktifkan.

`f64_values_compile_and_run_natively` menguji signature parameter/return, local mutable, aritmetika, comparison, negation, eksponen kecil, dan kedua stream pada native executable. Differential pipeline menjalankan program yang sama lewat backend AST dan HIR.


## `karakter`

`karakter` merepresentasikan satu Unicode scalar value tanpa alokasi atau drop, disimpan sebagai `i32` code point pada HIR/LLVM. Literal memakai apostrof dan menerima satu scalar; escaped newline/tab/NUL/quote/backslash didukung. Integer tidak otomatis menjadi karakter. `vout` dan `verr` mengodekan code point menjadi UTF-8 lewat native LLVM helper; pengujian mencakup output 1-, 2-, 3-, dan 4-byte serta kesamaan hasil AST/HIR. Escape Unicode bernomor dan operasi grapheme belum tersedia.


## Assertion `pastikan`

HIR merepresentasikannya sebagai call intrinsic ber-return `void` dengan tepat satu argumen `bool`. Verifier menolak arity/type yang diubah. AST dan HIR LLVM emit branch sukses/gagal; cabang gagal memanggil `llvm.trap` lalu `unreachable`. Ini membuat test source dapat menyatakan hasil yang diharapkan, sementara argumen dievaluasi satu kali.
