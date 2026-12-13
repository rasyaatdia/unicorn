# Laporan Field-Level Borrowing Phase 2

**Status saat Phase 2 selesai: PARTIAL.** Phase 2.1 memperluas hasil native aliasing; keputusan terbaru tetap PARTIAL dan tercatat di laporan lanjutan. Source lokal menjadi acuan. Perubahan Phase 1 yang sudah ada di working tree tetap dipertahankan; pemeriksaan awal menemukan banyak file lain yang sudah dimodifikasi dan tidak di-commit.

## 1. Kondisi source sebelum perubahan

Perify sudah memiliki `Place`, projection `Field`, CFG event akses place, pencatatan partial move, solver loan `may-active`/`definitely-active`, serta builder AST dan HIR. Namun pembuatan loan pada kedua builder masih mensyaratkan ekspresi `Name`, sehingga `vpin data.field` belum masuk ke loan sebagai projection. `diagnostics_loans` juga memakai fakta layout kosong, yang membuat solver tidak dapat menyimpulkan sibling field disjoint. Jalur compile default tetap menganalisis AST; strict-HIR menjalankan builder HIR langsung.

Baseline AST Struct codegen (8 tes) dan strict-HIR no-AST (19 tes) lulus. Baseline `cargo test -p vie-compiler perify:: -- --nocapture` gagal pada satu oracle ownership: transfer mencatat move binding yang belum dideklarasikan di state CFG.

## 2. Arsitektur yang diubah

AST dan HIR tetap membentuk CFG masing-masing, lalu menggunakan solver loan netral yang sama. Builder sekarang menerima Place hasil resolusi projection untuk operand borrow, dan mengomposisikan projection field ke place parent pada reborrow. Layout facts CFG dibuat dari pasangan projection yang sudah dibentuk builder setelah type resolution. Transfer ownership mengabaikan event akses binding yang belum hadir pada state deklarasi.

Tidak ada perubahan pada parser, sintaks publik, ABI, layout Struct, atau runtime. Tidak ada promosi HIR menjadi default.

## 3. File yang berubah untuk pekerjaan ini

- `crates/vie-compiler/src/perify.rs`: peminjaman AST berbasis Place, komposisi projection saat reborrow, fakta disjoint untuk CFG, dan guard transfer state.
- `crates/vie-compiler/src/perify/hir.rs`: peminjaman HIR berbasis Place dan komposisi projection saat reborrow.
- `crates/vie-compiler/tests/ast_struct_codegen.rs`: tes pipeline AST untuk sibling shared borrow dan konflik pada field yang sama.
- `crates/vie-compiler/tests/hir_production_no_ast.rs`: tes strict-HIR sepadan.
- `docs/UNICORN-FIELD-LEVEL-BORROWING-PHASE2.md`: laporan ini.

## 4. Semantik projection overlap

Root overlap dengan seluruh child. Prefix place overlap dengan descendant. Field siblings dianggap disjoint jika CFG memiliki bukti pasangan field berbeda pada parent projection yang sama; proof tersimpan scoped ke parent. Field yang sama tetap overlap. Dynamic index dan dereference tetap konservatif. Fakta CFG bergantung pada builder yang hanya menerbitkan projection setelah resolusi tipe; validasi forged HIR tetap menjadi tanggung jawab verifier.

## 5. Shared/exclusive field borrow

Loan sekarang membawa Place field, bukan hanya binding root, pada jalur AST dan HIR. Tes membuktikan dua shared loan pada sibling field diterima dan shared berhadapan exclusive pada field sama ditolak. Kode konflik yang ada tetap dipakai (`VUE-LOAN-010` untuk konflik pembuatan loan, `VUE-LOAN-015` untuk akses owner).

Tes baru saat ini hanya membuktikan semantic pipeline. Native aliasing untuk reference field belum dibuktikan. Backend tidak diubah, sehingga Phase 2 belum boleh mengklaim field borrow dapat digunakan sebagai reference native yang mengamati perubahan owner.

## 6. Reborrow dan loan ending

Hubungan parent-child, suspensi parent untuk child eksklusif, pemulihan setelah child berakhir, serta `vakh` sudah ada dalam registry/solver sebelum perubahan ini. Builder kini mempertahankan projection field saat reborrow. Cakupan ini belum membuktikan seluruh kombinasi nested reborrow pada CFG produksi, pemakaian parent-child lewat backend, ataupun lifetime penuh. Diagnostic terkait yang tersedia antara lain `VUE-LOAN-018`, `VUE-LOAN-020`, `VUE-LOAN-021`, dan `VUE-LOAN-011`.

## 7. Perbedaan AST/HIR

Builder AST menyelesaikan nama field berdasarkan tipe dan deklarasi Struct. Builder HIR membaca `HirExprKind::Field` beserta index hasil lowering, tanpa membangun AST kembali. Kedua builder memakai solver bersama. Strict-HIR tetap tidak menggunakan AST analysis path. Tes baru menguji keputusan sibling acceptance dan same-field rejection pada keduanya; parity penuh untuk seluruh daftar fitur belum tersedia.

## 8. Diagnostic

Tidak ada diagnostic baru. Kasus diuji memakai `VUE-LOAN-010` untuk konflik dua loan, `VUE-LOAN-015` untuk konflik akses, dan kode loan yang sudah ada untuk reborrow/ending. Pesan format loan yang ada menyebut jenis loan, place overlap, serta lokasi borrow dan akses. Variasi error source span dan semua unknown projection belum diuji pipeline.

## 9. Test baru

- `ast_perify_accepts_shared_borrows_of_sibling_fields`
- `ast_perify_rejects_conflicting_borrow_of_same_field`
- `strict_hir_perify_accepts_shared_borrows_of_sibling_fields`
- `strict_hir_perify_rejects_conflicting_borrow_of_same_field`
- `ast_perify_rejects_exclusive_borrow_of_immutable_field_owner`
- `strict_hir_perify_rejects_exclusive_borrow_of_immutable_field_owner`

Tes Phase 1 untuk nested Struct native codegen dan partial move tetap ada. Tes baru belum membangun dan menjalankan executable untuk field reference.

## 10. Oracle dan mutation testing

`cargo test -p vie-compiler perify:: -- --nocapture` lulus: 50 tes Perify, dan oracle melaporkan 340 kasus (`ACCEPT=60`, `REJECT=280`). Tidak ada perbedaan pada run tersebut.

Mutation suite lokal yang dijalankan: `perify_place_reborrow_mutation_suite.py` melaporkan PRM-001..002, 004..009 `KILLED`; PRM-003 dan PRM-010 `INVALID`. `perify_reborrow_semantics_mutation_suite.py` melaporkan RSM-001..009 `KILLED`. Tidak dihitung mutation score gabungan karena ada mutant invalid dan mutasi tersebut tidak mencakup seluruh mutation inventory Phase 2.

## 11. Validasi

Semua command validasi wajib dijalankan setelah perubahan terakhir:

- `cargo fmt --all`: lulus.
- `cargo fmt --all -- --check`: lulus.
- `cargo test -p vie-compiler perify:: -- --nocapture`: lulus, 50 passed.
- `cargo test -p vie-compiler --test ast_struct_codegen -- --nocapture`: lulus, 11 passed.
- `cargo test -p vie-compiler --no-default-features --features strict-hir --test hir_production_no_ast -- --nocapture`: lulus, 22 passed.
- `cargo test --workspace`: lulus.
- `cargo test --workspace --no-default-features --features strict-hir`: lulus.
- `cargo clippy --workspace --all-targets -- -D warnings`: lulus.

## 12. Fitur yang belum didukung atau belum dibuktikan

Belum dinyatakan selesai: full lifetime/region inference, drop/cleanup field-level, partial field move kompleks, dynamic-index disjointness, generic borrowing, lintas fungsi, collections/arrays, full AST/HIR parity matrix, seluruh branch/loop/reborrow kombinasi, serta native aliasing untuk field references. Klaim selesai untuk fitur-fitur tersebut memerlukan implementasi dan tes tersendiri.

## 13. Risiko teknis tersisa

Layout facts berasal dari projection dalam CFG dan mengandalkan type resolution pada builder serta HIR verifier. Fakta ini belum dimodelkan dari definisi layout sebagai objek global yang dibagikan eksplisit. Tes borrow field belum memeriksa LLVM lowering atau perilaku aliasing saat owner berubah. Native aliasing untuk exclusive field borrow belum dibuktikan. Karena itu acceptance semantic saat ini belum cukup untuk menjamin sound end-to-end native semantics.

## 14. Ringkasan akhir

Keputusan **PARTIAL**, bukan PASS. Field projection sudah diteruskan ke loan AST/HIR untuk kasus yang diuji, sibling shared borrow diputuskan disjoint, same-field conflict ditolak, oracle baseline diperbaiki dan validasi wajib lulus. Cakupan reborrow field, mutability, branch/loop penuh, dan reference native belum memenuhi definisi selesai Phase 2.

## Addendum Phase 2.1

Phase 2.1 menutup batas utama backend: AST LLVM dan HIR LLVM kini membentuk alamat field bertingkat dengan GEP menggunakan index layout Struct, dan borrower lokal menyimpan pointer ke field itu. Read dan write melalui borrower memakai pointer yang sama dengan owner. Executable native menguji shared read, exclusive field write, sibling exclusive/mixed loan, nested projection nonzero, dan nested reborrow. Kedua backend AST dan HIR diuji; strict-HIR tetap membangun CFG langsung dari HIR.

Baseline untuk Phase 2.1 tetap working tree non-clean: perubahan dari pekerjaan sebelumnya dipertahankan. Detail audit, batas type/ABI reference, matrix CFG, coverage oracle, hasil mutant final, dan keputusan akhir Phase 2.1 ada di [UNICORN-FIELD-LEVEL-BORROWING-PHASE2-1.md](UNICORN-FIELD-LEVEL-BORROWING-PHASE2-1.md). Status keseluruhan tetap **PARTIAL** karena compiler belum memiliki reference type/lifetime yang dapat dipindah antar fungsi atau disimpan dalam aggregate; yang telah dibuktikan adalah local lvalue borrow dan alias native selama loan hidup.
