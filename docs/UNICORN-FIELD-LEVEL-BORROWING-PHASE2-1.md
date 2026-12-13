# Unicorn Field-Level Borrowing Phase 2.1

**Keputusan: PARTIAL.** Native aliasing untuk local field borrow kini dibuktikan lewat executable. Batasannya adalah compiler belum memiliki reference type/lifetime sebagai tipe bahasa yang dapat disimpan di aggregate, dikembalikan fungsi, atau dipindahkan lintas fungsi. Sintaks publik dan ABI fungsi tidak berubah.

## 1. Baseline

Sebelum pekerjaan Phase 2.1, source tree sudah berisi perubahan pengguna/pekerjaan sebelumnya dan tidak bersih. `git status` awal menunjukkan 29 file tracked modified dan sejumlah file/direktori baru, termasuk perubahan compiler/runtime/toolchain, hasil Phase 2, fixture, dan recovery artifacts. Tidak ada reset, clean, checkout paksa, atau stash yang dijalankan.

Laporan [Phase 2](UNICORN-FIELD-LEVEL-BORROWING-PHASE2.md) menyebut semantic field loans dan AST/HIR sibling-disjoint test telah ada, tetapi backend masih belum membuktikan alias field. Audit menemukan codegen HIR hanya menerima borrow dari `Local` dan memetakan Storage pointer ke owner binding. Field read memakai `extractvalue`; assignment field membangun ulang aggregate via `insertvalue`. AST LLVM backend memiliki pola yang sama dan menolak field sebagai borrow. Type bahasa tidak memiliki `Type::Reference` atau operasi dereference; `Borrow` mempertahankan tipe nilai asal.

Baseline ini dicatat dari source aktif pada working tree, bukan archive. Perubahan lokal lama tidak dihapus.

## 2. Representasi reference sebelum perubahan

Borrow memiliki dua aspek yang berbeda:

- **Perify:** loan metadata compile-time dengan borrower, owner, Place, jenis loan, dan parent loan.
- **Backend root borrow:** local borrower diarahkan ke pointer storage owner yang sama. Ini sudah menghasilkan alias untuk binding root, tetapi bukan reference type yang tercatat dalam `Type` atau ABI.
- **Field borrow sebelum Phase 2.1:** belum memiliki pointer ke offset field. HIR codegen menolak operand bukan `Local`; AST LLVM juga menolak operand bukan `Name`.

Tidak ada pointer reference yang menyeberangi call boundary. ABI fungsi Struct/scalar tidak diubah.

## 3. Perubahan native reference representation

AST dan HIR LLVM generator sekarang menyelesaikan Place `Local`/`Field` secara rekursif sampai storage root, lalu menghasilkan GEP per field index. HIR menggunakan index field hasil lowering; AST menyelesaikan nama field melalui deklarasi Struct dan validasi `field_path`. Nested field menghasilkan rangkaian GEP yang typed terhadap layout Struct yang sama dengan codegen aggregate.

Binding borrower mendapat `Storage { ty: leaf_type, ptr: field_address }`. Shared borrower dibuat non-writable. Exclusive borrower mendapat writable Storage. Read lewat borrower melakukan load dari pointer tersebut; assignment menyimpan ke pointer tersebut. Reborrow dari local borrower menggunakan pointer yang sama, dan reborrow ke field turunannya membentuk GEP dari pointer borrower.

Tidak ada perubahan layout Struct, ABI fungsi, runtime checking, GC, VM, atau interpreter.

## 4. Bukti executable native aliasing

Regression test membangun executable native lalu menjalankannya. Tes mencakup:

- Shared borrow field: read lewat borrower dan owner menghasilkan nilai lokasi yang sama.
- Exclusive borrow nested field: baca 41 lewat borrower, tulis 42, lalu baca 42 lewat owner setelah `vakh`.
- Nonzero sibling field: pin `right` (index 1), ubah nilainya, dan pastikan `left` serta `right` tetap benar.
- Nested nonzero path: pin `Boxed.point.y`, ubah nilainya, lalu pastikan `point.x` dan field `tail` tidak berubah.
- Dua exclusive sibling loans dan mixed shared/exclusive sibling loans.
- Shared child dan exclusive-child/grandchild reborrow, parent kembali dapat mengakses alias setelah child berakhir.

AST test menjalankan executable lewat HIR backend dan AST backend. Strict-HIR test menjalankan executable dari HIR backend dan memastikan module tidak memuat AST functions. Output assertions memeriksa hasil owner setelah loan berakhir. Tes negatif AST dan HIR juga menolak borrow pada field yang sudah moved (`VUE-PERIFY-005`) dan write owner pada field yang sedang shared-borrow (`VUE-LOAN-015`).

## 5. Nested reborrow

Native test menguji exclusive parent → exclusive child pada field → shared grandchild. Grandchild dapat dibaca; setelah `vakh grandchild`, child dapat menulis; setelah `vakh child`, parent kembali dapat menulis field; setelah `vakh parent`, owner membaca perubahan akhir. Shared parent → shared child juga dibangun dan dijalankan.

Matrix Perify sebelumnya sudah menguji shared/exclusive conflict, parent suspension/recovery, parent tidak boleh berakhir sebelum child, invalid parent, dan konflik akses parent saat child aktif. Kombinasi selain yang disebut di sini tetap dibatasi oleh aturan reborrow Perify; tidak ada inferensi region penuh. Reference tidak dapat dikembalikan atau disimpan ke aggregate karena bahasa belum memiliki reference type.

## 6. CFG dan branch/loop

Ditambahkan matrix 11 program pada default AST/HIR parity. Kasus mencakup loan hanya pada satu branch, loan di kedua branch, loan diakhiri hanya pada satu branch, nested branch, loan dalam loop, reborrow dalam loop, break, continue, return ketika loan hidup, loan sebelum loop, dan owner field move pada satu branch. `perify_shadow` membandingkan keputusan, diagnostic, trace CFG, dan state AST/HIR. Strict-HIR menjalankan matrix program yang sama secara langsung dari HIR dan memeriksa keputusan produksinya.

Semantik join tetap konservatif melalui `maybe_active` union dan `definitely_active` intersection. Loan yang masih mungkin aktif pada salah satu predecessor tetap dapat memblokir akses konflik.

## 7. AST/HIR parity

AST builder membentuk Place dari root name dan menyelesaikan setiap field berdasar tipe Struct. HIR builder membentuk Place langsung dari `HirExprKind::Local/Field`; strict-HIR tidak memanggil AST analyzer. Kedua builder memakai solver Perify bersama. Matrix 11 kasus menunjukkan keputusan dan trace AST/HIR cocok, dan tes strict-HIR memeriksa keputusan HIR langsung.

Codegen AST dan HIR masing-masing diuji dengan executable native untuk field alias/reborrow. HIR belum dipromosikan menjadi default.

## 8. Projection/access matrix

Cakupan yang telah dijalankan:

- Root-place/child-place dan parent/nested-child overlap: Place overlap tests dan existing access regressions.
- Sibling projection: layout proof scoped ke parent; shared/shared, exclusive/exclusive, serta mixed shared/exclusive cases positif.
- Same field dan shared/exclusive pada field sama: negatif (`VUE-LOAN-010`).
- Read melalui shared dan exclusive borrower; write melalui exclusive borrower: executable.
- Shared loan mencegah owner write/move/reinitialization pada place overlap (`VUE-LOAN-015`).
- Reborrow, suspended parent, ended child, parent ending, dan cleanup: registry, production CFG matrix, dan test pipeline reborrow yang telah ada.
- Aggregate/root access versus field loan: prefix overlap konservatif; field-specific move/aggregate regressions Phase 1 tetap dijalankan.
- Nested Struct beberapa tingkat: AST/HIR Place dan native GEP.
- Dynamic index/dereference/unknown projection tetap `Unknown` dan tidak dianggap disjoint.

Matrix belum meliputi semua pasangan operasi sebagai produk Cartesian penuh. Jenis operasi yang belum memiliki konstruksi bahasa/type yang sesuai tetap tidak diklaim didukung.

## 9. Oracle coverage

Oracle existing Perify melaporkan 340 kasus: 60 ACCEPT dan 280 REJECT. Ini adalah oracle multi-owner loan/owner operation; angka tersebut **bukan** jumlah seluruh proyeksi field. Projection oracle terpisah mencakup prefix, nested field, sibling proof yang scoped ke parent, indeks konstan, serta unknown/dynamic projection; terdapat exhaustive nested overlap test sampai depth tiga.

Field-specific tambahan pada Phase 2.1 adalah matrix 11 sumber dengan AST/HIR trace parity dan native offset tests. Oracle reference independen tidak meniru LLVM address generation; bagian native diuji melalui executable dan mutation test GEP.

## 10. Mutation results

Mutation suites dijalankan ulang pada source final. Status akhir:

- Place/reborrow/native/CFG suite: PRM-001 sampai PRM-014 — **14 KILLED, 0 SURVIVED, 0 INVALID, 0 EQUIVALENT, 0 HARNESS_ERROR, 0 NOT_APPLICABLE**.
- Reborrow suite: RSM-001 sampai RSM-009 — **9 KILLED, 0 SURVIVED, 0 INVALID, 0 EQUIVALENT, 0 HARNESS_ERROR, 0 NOT_APPLICABLE**.

PRM-003 dan PRM-010 sebelumnya berstatus INVALID karena anchor mengacu API lama. Anchor diperbarui agar menargetkan `LayoutFacts` dan transfer state source aktif, lalu kedua mutant terbunuh. PRM-013 sempat gagal compile karena tipe iterator kosong ambigu; mutant diubah menjadi `empty::<LoanId>()`, lalu tes branch merge membunuhnya. Tidak ada kategori INVALID yang disamarkan menjadi KILLED.

Mutant final meliputi overlap field, exclusive conflict, parent-child relation, suspend/recovery, parent ending, native HIR/AST GEP offset, may-active branch join, dan loop loan ending propagation. Script: `tests/differential/perify_place_reborrow_mutation_suite.py` dan `tests/differential/perify_reborrow_semantics_mutation_suite.py`; hasil TOML berada di `tests/differential/PERIFY-PLACE-REBORROW-MUTATIONS-2026-12-11-FINAL-RERUN-2.toml` dan `tests/differential/PERIFY-REBORROW-SEMANTICS-MUTATIONS-2026-12-11-FINAL-RERUN-2.toml`.

## 11. File yang berubah pada Phase 2.1

- `crates/vie-compiler/src/llvm_hir.rs`: GEP field address dan borrower storage alias.
- `crates/vie-compiler/src/lib.rs`: AST LLVM GEP field address dan borrower storage alias.
- `crates/vie-compiler/tests/ast_struct_codegen.rs`: native aliasing, nested reborrow, sibling loans, parity CFG matrix, dan offset tests.
- `crates/vie-compiler/tests/hir_production_no_ast.rs`: native strict-HIR aliasing/reborrow serta branch/loop CFG matrix.
- `tests/differential/perify_place_reborrow_mutation_suite.py`: mutant source aktif, integration-test modes, native offset, branch join, dan loop cleanup.
- `tests/differential/PERIFY-PLACE-REBORROW-MUTATIONS-2026-12-11-FINAL-RERUN-2.toml`: hasil suite final.
- `tests/differential/PERIFY-REBORROW-SEMANTICS-MUTATIONS-2026-12-11-FINAL-RERUN-2.toml`: hasil rerun RSM.
- `docs/UNICORN-FIELD-LEVEL-BORROWING-PHASE2.md` dan laporan ini.

Semua file tersebut berada pada tree yang sebelumnya sudah berisi perubahan. Tidak ada perubahan lokal lama yang di-reset atau dibuang.

## 12. Validasi aktual

Command final dijalankan setelah perubahan implementasi dan regression tests:

- `cargo fmt --all`: lulus.
- `cargo fmt --all -- --check`: lulus.
- `cargo test -p vie-compiler perify:: -- --nocapture`: lulus, 50 passed.
- `cargo test -p vie-compiler --test ast_struct_codegen -- --nocapture`: lulus, 20 passed. Termasuk executable tests AST/HIR.
- `cargo test -p vie-compiler --no-default-features --features strict-hir --test hir_production_no_ast -- --nocapture`: lulus, 30 passed.
- `cargo test --workspace`: lulus.
- `cargo test --workspace --no-default-features --features strict-hir`: lulus.
- `cargo clippy --workspace --all-targets -- -D warnings`: lulus.

Native test membangun dan menjalankan executable; assertions memeriksa stdout dan status proses.

## 13. Belum didukung dan risiko

Belum ada `Type::Reference`, parameter/return reference, reference di dalam Struct/aggregate, borrow lintas fungsi, full lifetime/region inference, field-level drop/cleanup, dynamic-index disjointness, collection/array borrowing, atau generic borrowing. Borrow adalah ekspresi local yang bertipe seperti referent, sedangkan backend mengikat storage local ke pointer owner/field. Batas ini harus dipertahankan sampai reference type, lifetime, dan ABI dirancang serta diverifikasi.

Pointer field hanya aman jika Perify sukses. Borrower yang sudah berakhir atau owner yang dipindah ditolak sebelum codegen oleh pipeline compiler. Tidak ada runtime borrow checker. Risiko tersisa berada pada ekspansi fitur di luar local lvalue: storing/returning/calling dengan reference belum memiliki representasi bahasa dan tidak boleh diterima.

## 14. Keputusan

**PARTIAL.** Native local field aliasing dan nested reborrow telah dibuktikan dengan executable pada AST backend, HIR backend, dan strict-HIR. Matrix branch/loop, projection access, oracle, mutation, workspace, serta Clippy lulus. Status belum PASS karena compiler belum mendeskripsikan local alias sebagai reference type/lifetime formal dan belum mendukung reference escaping melalui aggregate atau function boundary. Tidak ada promosi HIR ke default.
