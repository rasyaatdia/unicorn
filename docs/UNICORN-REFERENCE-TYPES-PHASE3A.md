# Unicorn Phase 3A — Reference Type Foundation

**Keputusan: PARTIAL.** Compiler kini memiliki representasi internal reference type dan region, pemeriksaan tipe untuk local reference, dereference native lokal, serta penolakan compile-time untuk akses yang tidak diizinkan. Grammar publik dan ABI fungsi tidak berubah. Reference lintas fungsi, return reference, reference di Struct, dan full lifetime inference belum didukung.

## 1. Baseline dan perlindungan working tree

Laporan [Phase 3 audit](UNICORN-REFERENCE-TYPES-LIFETIME-PHASE3.md) dan [Phase 2.1](UNICORN-FIELD-LEVEL-BORROWING-PHASE2-1.md) dibaca sebelum perubahan. Baseline Phase 2.1 menyatakan local field borrowing dan aliasing native telah dibuktikan dengan executable pada AST dan strict-HIR; validasi yang diminta saat itu lulus. Audit Phase 3 menyatakan belum ada first-class reference type, dereference, lifetime pada signature, reference lintas fungsi, reference return, atau reference field.

Sebelum pekerjaan, `git status --short` memperlihatkan working tree kotor dengan 59 entri (30 tracked modified dan 29 untracked). Termasuk file compiler, test, dokumentasi, patch/recovery artifacts, runtime dan toolchain. Tidak ada reset, clean, checkout paksa, atau stash. Perubahan awal tidak dibuang. Source yang sudah kotor disentuh untuk implementasi Phase 3A; file baru Phase 3A adalah `crates/vie-compiler/src/reference.rs` dan laporan ini.

## 2. Desain tipe reference

`vie_syntax::Type` kini mempunyai bentuk internal:

```rust
Type::Reference {
    kind: ReferenceKind, // Shared atau Exclusive
    referent: Box<Type>,
    region: RegionId,
}
```

`ReferenceKind` dan `RegionId` merupakan data semantic, bukan LLVM type. `ReferenceType::new` memvalidasi bentuk tipe referent yang saat ini diizinkan dan menolak `void` maupun nested reference referent yang belum didukung. Origin place dan identitas loan tetap dikelola Perify; region id lokal dikaitkan dengan loan id saat lowering HIR. Jadi tipe reference, pointer LLVM, dan metadata loan tetap konsep terpisah.

Representasi sudah tersedia di AST type, HIR expression type, verifier, dan lowering backend. Reference local harus terbentuk dari borrow dengan kind dan referent yang cocok. Tipe anotasi dan tipe argument/reference yang tidak cocok ditolak. Tipe reference internal bukan bukti bahwa program sumber dapat menuliskannya.

## 3. Keputusan sintaks

Tidak ada sintaks reference/lifetime yang diratifikasi dalam grammar aktif. Parser tidak diubah dan tetap menolak bentuk ilustratif seperti `ref<i32>` atau prefix dereference. AST memiliki operator dereference internal agar semantic/HIR/codegen dapat menguji subset ini, tetapi parser sumber tidak memproduksinya.

Proposal untuk keputusan lanjutan:

- `ref<'a, T>` / `refm<'a, T>` menyatakan kind dan lifetime eksplisit, tetapi membutuhkan grammar lifetime dan aturan parameter signature.
- `ref<T>` / `refm<T>` lebih ringkas, tetapi memerlukan aturan elision dan relasi asal yang tegas terutama untuk return.
- `&'a T` / `&mut 'a T` familier, tetapi memerlukan keputusan bahwa `&`/`mut` adalah konvensi publik Unicorn serta aturan precedence dan formatter.

Belum ada alternatif yang dipilih sebagai sintaks bahasa. Tidak ada grammar publik baru yang diam-diam diterima.

## 4. Region architecture

Modul `vie_compiler::reference` menyediakan fondasi yang dapat diuji: `RegionId`, origin (owner dan parent region), deklarasi region, constraint `outlives`, serta flow state dengan `may_active`, `definitely_active`, dan invalidated owners. Merge CFG memakai union untuk kemungkinan loan aktif, intersection untuk loan yang pasti aktif, dan union untuk invalidasi owner, sehingga merge konservatif. Constraint solver memeriksa asal/parent, siklus relasi, urutan end, owner invalidation, dan pemakaian region.

HIR verifier mendaftarkan region reference local dengan origin owner/loan. Pemakaian, `vakh`, move, branch dan loop yang relevan tetap diperiksa melalui solver CFG Perify produksi sebelum native codegen. Strict-HIR membangun Place/CFG dari HIR dan tidak memakai AST analyzer atau AST CFG builder.

Ini **fondasi**, bukan full lifetime inference. Belum ada region parameter function, propagation lintas call, outlives inference untuk return, atau region yang dapat disimpan dalam aggregate. Tidak ada klaim bahwa nomor scope saja menyelesaikan lifetime; CFG/loan state tetap menjadi sumber keputusan akses.

## 5. Dereference dan semantic checking

AST internal `UnaryOp::Deref` dan HIR `HirExprKind::Deref` memerlukan operand bertipe reference. Hasil dereference memiliki tipe referent; verifier memeriksa kembali kecocokan tipe hasil. Dereference non-reference dan mismatch hasil ditolak.

Untuk subset local yang diuji:

- Shared reference dapat dibaca.
- Exclusive reference dapat dibaca dan ditulisi.
- Write melalui shared reference ditolak.
- Read/write melalui binding reference melewati loan Perify sehingga use-after-`vakh` atau owner move yang konflik ditolak sebelum codegen.
- Borrow annotation harus cocok dengan kind dan referent asal.

AST test fixture membentuk operator/type internal setelah parsing program dasar; ini menguji jalur compiler internal tanpa menambah syntax publik. Strict-HIR memakai fixture HIR internal langsung.

## 6. Native lowering dan batas ABI

Reference local dilower menjadi pointer ke storage referent yang sama: local root atau alamat field dari GEP Phase 2.1. Dereference membaca dari alamat tersebut; assignment melalui exclusive reference menulis ke alamat yang sama. Executable AST/HIR test membuktikan pembacaan nilai asal dan bahwa perubahan lewat exclusive ref terlihat kembali melalui owner setelah loan berakhir.

LLVM pointer tidak dianggap sebagai jaminan soundness. Reference pada parameter/return function ditolak, begitu juga reference pada field Struct, sebelum ABI/layout dapat menerima pointer tersebut. Karena itu ABI fungsi, layout Struct, runtime, dan model native AOT tidak berubah. Tidak ada interpreter, VM, GC, atau runtime borrow checker.

## 7. AST/HIR integration dan diagnostics

AST checker, HIR lowering, HIR verifier, Perify AST/HIR path, dan kedua native backend mengenali subset internal yang sama. Strict-HIR mengonsumsi HIR langsung. Jalur HIR tidak dipromosikan menjadi default.

Kode diagnostic yang digunakan/dicadangkan dalam implementasi ini:

- `VUE-REF-001`: reference pada function parameter belum didukung.
- `VUE-REF-002`: reference return belum didukung.
- `VUE-REF-003`: reference field/storage dalam Struct belum didukung.
- `VUE-REF-004` sampai `VUE-REF-008`: bentuk construction/region/origin atau kind/referent reference lokal tidak valid.
- `VUE-REF-009` / `VUE-REF-010`: dereference non-reference atau tipe hasil dereference tidak cocok.
- `VUE-REF-011`: write melalui shared reference.

Loan conflict dan penggunaan setelah loan berakhir memakai diagnostic Perify yang sudah ada, bukan diagnostic duplikat. Parser tetap menghasilkan syntax error untuk notasi reference/dereference yang belum disahkan.

## 8. Tests, parity, dan oracle

Ditambahkan unit test representasi/constraint region, termasuk oracle kecil yang menghitung relasi outlives secara independen lewat rantai parent terbatas, konservatisme may/must merge, invalidation dan end. Hasil `cargo test -p vie-compiler reference:: -- --nocapture`: **8 passed**.

Ditambahkan pipeline test AST/HIR untuk shared read, exclusive read/write, perubahan terlihat pada owner, mismatch kind/referent, shared write rejection, use-after-`vakh`, dan merge branch/loop konservatif. Executable AST dan HIR dijalankan untuk kasus native read/write. Test strict-HIR menambahkan adversarial verifier/type/region cases dan native executable dari HIR langsung.

Oracle Perify existing tetap melaporkan **340 kasus: 60 ACCEPT, 280 REJECT, 0 mismatch**. Angka tersebut menguji ownership/loan oracle, bukan oracle reference/region penuh. Region foundation memiliki bounded parent-chain oracle pada unit tests; belum ada differential reference oracle end-to-end yang membandingkan seluruh type, origin, outlives dan CFG semantics.

Mutation testing khusus reference Phase 3A tidak dijalankan: harness Phase 2.1 menargetkan projection/reborrow dan tidak menguji perubahan reference type/region. Untuk Phase 3A: **KILLED: belum diukur; SURVIVED: belum diukur; INVALID: belum diukur; NOT_APPLICABLE: belum ditentukan**. Hasil mutation Phase 2.1 yang terdokumentasi tetap baseline terpisah dan tidak diklaim ulang sebagai coverage Phase 3A.

## 9. File implementasi Phase 3A

- `crates/vie-syntax/src/lib.rs` — internal reference type, region/kind, dan dereference AST operator; grammar parser tidak diperluas.
- `crates/vie-compiler/src/reference.rs` — reference model dan region constraint foundation beserta unit tests.
- `crates/vie-compiler/src/lib.rs` — AST checking, reference local lowering/codegen, pointer lowering gate untuk ABI/Struct, native dereference/assignment.
- `crates/vie-compiler/src/hir.rs` — HIR Deref, reference typing/origin checks, region verification.
- `crates/vie-compiler/src/llvm_hir.rs` — HIR native dereference/write dan Perify validation gate.
- `crates/vie-compiler/src/perify.rs` dan `crates/vie-compiler/src/perify/hir.rs` — dereference access diturunkan menjadi access loan pada Place referent.
- `crates/vie-compiler/tests/pipeline.rs` — AST/HIR parity, semantic rejection dan native execution cases.
- `crates/vie-compiler/tests/hir_production_no_ast.rs` — strict-HIR verifier, Perify, parity cases dan native execution.
- `toolchain/vie/src/main.rs` — representasi nama tipe internal yang exhaustive.
- `docs/UNICORN-REFERENCE-TYPES-PHASE3A.md` — laporan ini.

Daftar ini adalah file yang disentuh untuk implementasi Phase 3A; status tree keseluruhan juga berisi banyak perubahan pengguna/baseline terdahulu.

## 10. Validasi aktual

Semua perintah berikut dijalankan setelah perubahan source dan test; hasilnya lulus:

| Perintah | Hasil |
|---|---|
| `cargo fmt --all` | exit 0 |
| `cargo fmt --all -- --check` | exit 0 |
| `cargo test -p vie-compiler reference:: -- --nocapture` | 8 passed |
| `cargo test -p vie-compiler perify:: -- --nocapture` | 50 passed; oracle 340, tanpa mismatch |
| `cargo test -p vie-compiler --test ast_struct_codegen -- --nocapture` | 20 passed |
| `cargo test -p vie-compiler --no-default-features --features strict-hir --test hir_production_no_ast -- --nocapture` | 39 passed, termasuk test Phase 3A |
| `cargo test --workspace` | exit 0 |
| `cargo test --workspace --no-default-features --features strict-hir` | exit 0 |
| `cargo clippy --workspace --all-targets -- -D warnings` | exit 0 |

Executable tests baru membangun dan menjalankan native AST/HIR dan strict-HIR cases untuk dereference; test asserts output serta nilai owner sesudah loan selesai. Keberhasilan regresi tidak berarti fitur lintas fungsi sudah diuji.

## 11. Batasan, risiko, dan status

Belum didukung: syntax publik reference/dereference, reference parameter atau argument lintas fungsi, reference return, region signature/parameter, lifetime inference penuh, reference field/aggregate, copy semantics untuk reference, nested reference referent, generic/array/collection reference, dan differential/mutation oracle reference lengkap. Fitur tersebut ditolak atau belum dapat dibentuk dari source; tidak dianggap selesai.

Risiko yang tersisa adalah perluasan reference ke assignment, reborrow kompleks, nested region, call graph dan return tanpa relasi region formal dapat meloloskan dangling alias jika hanya mengandalkan LLVM pointer atau scope number. ABI native harus tetap tertutup bagi reference escape sampai constraint lintas fungsi tersedia dan dibuktikan.

**Status akhir: PARTIAL.** Reference type menjadi bagian internal type system, verifier dan local codegen; dereference subset internal telah diuji secara semantic dan melalui executable native; region foundation dan AST/HIR parity tersedia. PASS belum tercapai karena belum ada syntax/API yang disahkan, function-boundary borrowing, full lifetime proof, reference return/storage, dan oracle/mutation reference penuh.
