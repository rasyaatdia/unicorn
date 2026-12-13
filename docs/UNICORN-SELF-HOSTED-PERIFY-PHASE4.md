# Laporan Phase 4 — Self-Hosted Perify (Ownership Completeness)

Dokumen ini mencatat arsitektur, cakupan aturan, integrasi pipeline, hasil differential test, mutation testing, serta hasil bootstrap **Stage 1 -> Stage 2 -> Stage 3** untuk sistem analisis ownership dan borrowing **Perify** yang ditulis dalam bahasa Unicorn (`compiler/src/`). Bootstrap self-hosting dasar terbukti; compiler produksi/CLI `vie` belum sepenuhnya self-hosted, Stage 1 masih memakai bootstrap Rust, dan self-hosting penuh belum selesai.

## 1. Arsitektur Perify Self-Hosted (`compiler/src/`)

| Modul | Peran |
| :--- | :--- |
| `compiler/src/perify_cfg.un` | Pembangun Control-Flow Graph (`pf_build_cfg`) dan verifier (`pf_verify_cfg`): `BindingId` dengan lexical scoping & shadowing, `LoanInfo`, basic block untuk statement berurutan, `jika`/`jika tidak`, `selama`, `hentikan`, `lanjutkan`, `kembalikan`, `holder_loan` untuk field referensi struct, serta pelacakan origin parameter & scope-lifetime. |
| `compiler/src/perify_solver.un` | Solver dataflow forward fixed-point (`pf_solve_cfg`): lattice ownership (`Alive`, `Moved`, `MaybeMoved`), `may_active` loan (union pada join), `definite_active` loan (intersection pada join), lattice provenance `local_ref_vec` (`NoLocalRef`, `HoldsLocalRef`, `MaybeLocalRef`), overlap projection path (`pf_places_overlap`), serta diagnostik. |
| `compiler/src/perify.un` | Entry point `perify_check_program(ast)` yang dijalankan pada `compiler/src/main.un` sebelum `cg_program(ast)`. |

Ekstensi pendukung di frontend/backend `.un`:
- `compiler/src/lexer.un`: keyword `vpin`, `vpinm`, `vakh`, `vlih`, `rujukan`, `rujukan_eksklusif`, `rujukan_dari`, `rujukan_eksklusif_dari`.
- `compiler/src/parser.un`: parsing `vpin <expr>`, `vpinm <expr>`, `vlih <expr>`, `vakh <ident>`, `*<expr>`, `*<ident> = <expr>`, `rujukan<T>`, `rujukan_eksklusif<T>`, `rujukan_dari<param, T>`, `rujukan_eksklusif_dari<param, T>`, `node_line`, `func_files`, dan `func_ret_origins`.
- `compiler/src/codegen.un`: emisi LLVM IR untuk `rujukan<T>`/`rujukan_eksklusif<T>` (`ptr`), `vpin`/`vpinm` (termasuk GEP field struct), dereference load/store (termasuk field referensi struct), `vlih`, dan `vakh`.

## 2. Cakupan Aturan & Diagnostik yang Terbukti

Aturan yang diimplementasikan dan diverifikasi secara diferensial terhadap Rust Perify oracle:
- **Ownership & Move**: `Alive`, `Moved`, `MaybeMoved`, shadowing berbasis `BindingId`, `VUE-PERIFY-001` (use-after-move, double move, maybe-moved setelah branch, mutasi/penggunaan setelah move).
- **Borrowing & Loan Tracking**: shared borrow (`vpin`) bersamaan, exclusive borrow (`vpinm`) tunggal, konflik shared/exclusive dan exclusive/exclusive (`VUE-LOAN-010`), mutabilitas binding (`VUE-TYPE-002`), write melalui shared reference (`VUE-LOAN-013`), akses owner saat loan aktif (`VUE-LOAN-015`), pengakhiran loan `vakh` dan penggunaan setelah `vakh` (`VUE-LOAN-012`, `VUE-LOAN-011`), reborrow (`VUE-LOAN-010`, `VUE-LOAN-020`, `VUE-LOAN-019`).
- **Disjoint Field-Level Borrowing**: `vpin(p.a)` dan `vpinm(p.b)` diizinkan bersamaan, sedangkan `vpin(p.a)` dan `vpinm(p.a)` ditolak (`VUE-LOAN-010`).
- **Multi-Parameter Reference Origin**: dukungan `rujukan_dari<param, T>` dan `rujukan_eksklusif_dari<param, T>`, pemilihan parameter origin kedua (`pilih(rx, ry)`), penerusan origin pada pemanggilan bersarang, penolakan origin ambigu tanpa `_dari` (`VUE-TYPE-002`), serta penolakan ketidaksesuaian origin lintas cabang (`VUE-REF-011`).
- **Struct Reference Fields & Cross-Branch Reassignment (Phase 3C–3E)**:
  - Pelacakan loan pada konstruksi `Holder { r: vpin(x) }` serta nested `Outer { inner: Inner { r: vpin(x) } }` (`pf_collect_struct_loans`), konflik multi-field (`VUE-LOAN-010`), penulisan melalui shared reference field `s.r = 4` (`VUE-LOAN-013`), konflik owner saat holder aktif (`VUE-LOAN-015`), dan penolakan escape struct yang memegang referensi lokal (`VUE-TYPE-002`).
  - Reassignment `s = S { r: vpin(y) }` dan `s = p` lintas cabang dengan `may_active` union & `definite_active` intersection serta lattice `local_ref_vec`: pelepasan loan lama saat reassignment tak bersyarat, penguncian owner lama saat reassignment bersyarat (`VUE-LOAN-015`), penolakan pinjaman ke variabel dengan scope lebih pendek (`VUE-REF-025`), dan penolakan return struct yang mungkin memegang referensi lokal (`VUE-REF-025`).

## 3. Hasil Differential Test, Mutation Test & Native Integration (`compiler/tests/`)

Catatan historis: run terdahulu melaporkan seluruh **30 kasus uji diferensial** di `compiler/tests/perify_diff_test.py` (Rust `vie` vs `target/unicorn-stage2` vs `target/unicorn-stage3`) lulus 100%. Harness saat ini memakai invocation CLI lama tanpa opsi wajib `--target` dan `--data-layout`; hasil tersebut bukan validasi ulang terkini dan harness harus diperbarui sebelum run baru:
- **8 kasus positif valid** (`valid_shared_borrows_and_vakh`, `valid_exclusive_borrow_write_and_restore`, `valid_disjoint_field_borrows`, `valid_loop_break_continue_and_shadowing`, `valid_struct_ref_field_read_and_write`, `valid_multi_param_select_second_origin`, `valid_multi_param_nested_call_origin`, `valid_unconditional_struct_ref_reassignment`): diterima oleh ketiganya, dan executable native hasil `unicorn-stage2` & `unicorn-stage3` berjalan dengan stdout persis sesuai kontrak.
- **22 kasus negatif**: ditolak sebelum codegen oleh Rust, Stage 2, dan Stage 3 dengan kode diagnostik yang sesuai (`VUE-PERIFY-001`, `VUE-LOAN-010`, `VUE-LOAN-012`, `VUE-LOAN-013`, `VUE-LOAN-015`, `VUE-LOAN-019`, `VUE-LOAN-020`, `VUE-REF-011`, `VUE-REF-025`, `VUE-TYPE-002`).
- **Mutation Testing (`compiler/tests/perify_mutation_test.py`)**: **9/9 mutan terbunuh** (`VUE-PERIFY-001`, `VUE-LOAN-010`, `VUE-LOAN-013`, `VUE-LOAN-015`, `VUE-LOAN-012`, `VUE-TYPE-002`, `VUE-REF-011`, `VUE-REF-025` struct return, `VUE-REF-025` shorter scope).

## 4. Bukti Bootstrap Berulang (Stage 1 -> Stage 2 -> Stage 3)

Gunakan prosedur reproduksi aman dengan output segar, pemeriksaan exit code/executable, target triple, dan data layout pada [`UNICORN-SELF-HOSTING-STAGE2.md`](UNICORN-SELF-HOSTING-STAGE2.md). Perintah versi lama pada laporan historis tidak lagi dipakai karena CLI `main.un` kini mewajibkan `--target`, `--data-layout`, dan `-o`.

- Reproduksi terdokumentasi sebelumnya menghasilkan IR **18.333 baris**. Reproduksi baru 2026-12-13 menghasilkan IR **18.439 baris** yang identik byte-per-byte; SHA-256 kedua file adalah `bf723804407134bb3a0ed1e253dd7ea80680db8c84ed96c1c53127043de413b1`. Perbedaan ukuran menunjukkan source/build berubah di antara snapshot; bukti baru menggunakan nama output baru dan memverifikasi tahap berhasil.
- Bootstrap ini memakai Rust untuk Stage 1 dan tidak memverifikasi seluruh workspace Cargo.
- Selama kompilasi Stage 2 dan Stage 3, Perify self-hosted memeriksa seluruh 9 file sumber `.un` milik compiler sendiri sebelum codegen native.

## 5. Keterbatasan yang Masih Ada

1. **Deteksi Konflik Alias Argumen Eksklusif (`VUE-REF-016`)**: Saat dua parameter `rujukan_eksklusif<T>` menerima alias dari loan yang sama pada satu pemanggilan fungsi, Rust memeriksa `conflicting_arguments` berbasis `RegionId`; pemeriksaan alias argumen penuh di Perify self-hosted belum diimplementasikan.
2. **Validasi `RegionId` Eksplisit Lintas Field**: Reassignment per-field referensi secara terpisah (`s.r = vpin(y)`) masih memperlakukan `holder_loan` secara kolektif per reassignment struct (`s = ...`) dan per-field write (`s.r = val`).
3. **Bootstrap Rust Tetap Dipertahankan**: Sesuai arsitektur, Rust Perify dan strict-HIR tetap menjadi bootstrap dan oracle pembanding.

## Checkpoint implementasi — nested AssignField and holder transfer (2026-12-13)

Checkpoint ini memperbarui catatan lama di atas tentang reassignment reference field dan invocation harness.

- `AssignField` yang mengganti subtree Struct kini mengumpulkan loan dari Construct RHS, mengakhiri loan lama secara kondisional hanya bila tidak ada child reborrow aktif, dan mempertahankan mapping holder/path tanpa menghapus metadata statis saat lowering cabang.
- CFG/dataflow kini melacak ketersediaan mapping holder secara path-sensitive. Field yang diganti pada salah satu cabang tetap memiliki holder yang definite setelah join bila setiap jalur mempunyai loan untuk path tersebut. Write melalui reference field memilih loan berdasarkan holder CFG yang aktif.
- Move nested Struct dari scope/cabang ke field tujuan memindahkan mapping loan yang sama ke holder path baru. Loan tidak dibuat ulang, tidak berakhir di scope sumber jika holder tujuan hidup lebih lama, dan tetap berakhir saat scope destination berakhir. Parent-child loan yang masih aktif menahan parent sampai alias berakhir.
- Regression harness diperbarui untuk CLI sekarang (`--target`, `--data-layout`, `-o`) dan menerima binary Stage 2/3 melalui environment variables. Run terbaru: 40 kasus Stage 2/3 lulus, 10 kasus yang menyentuh konstruk yang belum didukung compatibility AST Rust dijalankan sebagai self-hosted-only; seluruh positif native dan negatif memeriksa diagnostic. Mutation suite lama lulus 9/9.
- Reproduksi Android AArch64 dengan output baru Stage 1→2→3 berhasil. IR Stage 2/3 masing-masing 20.395 baris, byte-identik, hash `a17475af024c069dfab9eb476412bbdbe92f14e928b7f5627f994f424ea67e45`. Stage 3 native smoke menghasilkan `120`, `30`, `Self-hosted Unicorn OK!`, `1` (exit 0).

Batasan: konstruksi reference langsung dalam RHS AssignField belum mempunyai parity dengan compatibility AST Rust; regressions itu sengaja memverifikasi perilaku Stage 2/3 dan HIR Strict terpisah. Transfer loan oleh Move nested Struct sudah diuji lintas branch; pemindahan reference field melalui seluruh bentuk Call/alias interprocedural di Perify self-hosted masih memerlukan cakupan tambahan. Perify self-hosted tetap membangun CFG dari AST, dan CLI produksi masih berbasis Rust. Full self-hosting belum tercapai.
