# Checkpoint akhir — Perify Multi-Binding Oracle Expansion

Tanggal: 2026-12-10. Status checkpoint: **PASS untuk deliverable dan gate yang tercatat; PARTIAL untuk kesiapan migrasi produksi**. Produksi tetap memakai keputusan Perify AST.

## Perubahan file

File yang dibuat:

- `docs/PERIFY-MULTI-BINDING-ORACLE.md` — domain oracle, cara menghitung expected result, keterbatasan, dan rekomendasi.
- `docs/PERIFY-MULTI-BINDING-CHECKPOINT.md` — checkpoint hasil ini.
- `tests/differential/hir_multi_binding_mutation_suite.py` — runner sembilan mutant pada salinan workspace sementara.
- `tests/differential/HIR_MULTI_BINDING_MUTATION_RESULTS.toml` — bukti hasil mutant.

File yang diubah:

- `crates/vie-compiler/src/perify/loan_oracle.rs` — enumerasi ownership empat binding, loan tiga ID, model referensi dua owner, dan delapan CFG cleanup dengan state merge yang diharapkan.
- `crates/vie-compiler/tests/pipeline.rs` — matriks AST/HIR shadow multi-owner 11 program/12 fungsi.
- `docs/PERIFY-HIR-READINESS.md`, `docs/PERIFY-HIR-SHADOW.md`, `docs/STATUS.md` — tautan dan catatan perluasan tanpa menghapus histori.

Tidak ada file yang dihapus. Tidak ada perubahan produksi pada analyzer/solver, grammar, API, atau backend dalam pekerjaan checkpoint ini.

## Hitungan yang benar-benar diuji

- Ownership oracle: **1.200 CFG**, tiga bentuk (linear/diamond/loop), empat binding yang dimodelkan (satu parameter dan tiga local), urutan event panjang maksimum tiga.
- Loan may/must oracle: **777 CFG**, tiga LoanId (exclusive root owner A, shared child, shared root owner B), tiga bentuk (linear/diamond/loop), urutan event panjang maksimum tiga.
- Cleanup oracle tambahan: **8 CFG** eksplisit, state setelah cleanup dan merge ditegaskan melalui assertion.
- Dengan demikian perluasan ini menjalankan **1.985 CFG** (1.200 + 777 + 8). Baseline terpisah berisi **777 CFG loan tunggal** tetap ada; jika dijumlah lintas kategori suite, total inventori yang dieksekusi adalah **2.762 CFG-case**, bukan 2.762 graf unik.
- Model semantik dua owner: **77 kombinasi/kasus** (73 exhaustive root-operation sequence sepanjang ≤2, ditambah 4 kasus targeted) pada dua binding owner. Test membandingkan keputusan model dengan compile dan `perify_shadow`.
- Source AST/HIR shadow tambahan: **11 program / 12 fungsi**. Ini adalah tambahan; tidak mengubah angka historis.
- Batas domain eksplisit; hasil tidak menyatakan kesetaraan semua CFG/program.

## Hasil pengujian

- Model dua owner: `independent_two_owner_model_checks_binding_and_loan_isolation` — **lulus**, 77 kasus, mismatch assertion 0.
- Cleanup: `independent_scope_cleanup_cfg_examples_check_every_merge_state` — **lulus**, 8 CFG.
- Loan multi-ID: `independent_multi_loan_may_must_oracle_covers_branch_loop_and_cleanup` — **lulus**, 777 CFG.
- Source shadow: `hir_shadow_multi_owner_cleanup_and_binding_identity_matrix` — **lulus**, 11 program/12 fungsi; AST/HIR mismatch, false acceptance, false rejection = **0 / 0 / 0** pada set ini.
- `cargo test --workspace` — **lulus: 94 test, 0 gagal** (56 unit compiler, 21 pipeline, 4 build, 2 runtime, 1 stdlib, 10 syntax; executable vie 0 unit test).
- `cargo fmt --all -- --check` — **lulus**.
- `cargo clippy --workspace --all-targets` — **lulus**, tanpa warning.
- Native borrow regression — **lulus** sebagai bagian dari 21 pipeline tests, termasuk `borrow_surface_compiles_and_runs_natively`, `shared_loans_coexist_and_exclusive_reborrow_restores_parent`, dan test native reborrow/parameter.
- Android AArch64 smoke — host aktual `aarch64-linux-android`; `cargo run -q -p vie -- run contoh/halo.un` **lulus**, output `Halo dari Unicorn` dan `16`.
- Manifest/package artifact checks — **tidak dijalankan**; milestone tidak mengubah manifest distribusi atau artefak paket.

## Mutation testing

Runner baru mengeksekusi **9 mutant** pada workspace salinan sementara: kolisi BindingId, kolisi LoanId, parent-child salah, end satu loan mengakhiri semuanya, cleanup terlalu dini, merge may/must salah, cleanup break hilang, owner tertukar, cleanup continue hilang.

Hasil aktual: **9 killed, 0 survived, 0 invalid, 0 equivalent**, denominator `killed + survived` = **9**. Hasil rinci per mutant ada di `HIR_MULTI_BINDING_MUTATION_RESULTS.toml`. Inventory historis tidak ditimpa.

## Keputusan produksi dan batas

Kode pipeline aktual tetap mengambil hasil AST sebagai keputusan: setelah menjalankan analisis AST dan HIR, pipeline mengembalikan `ast_result?`. Checkpoint ini tidak mengalihkan jalur produksi dan tidak mengubah solver. Shadow test memanggil pembanding AST/HIR, tetapi keduanya masih berbagi solver CFG produksi. Reference models independen hanya memeriksa domain bounded yang dijelaskan di atas.

**Keputusan akhir: PARTIAL untuk migrasi Perify HIR ke produksi.** Bukti perluasan dan quality gates milestone ini lulus; jangan mengartikan PASS tersebut sebagai kesetaraan seluruh program. Pertahankan AST sebagai keputusan produksi, dan lakukan review independen serta perluasan domain sebelum migrasi terpisah.

## Yang tidak dilakukan / belum diketahui

- Tidak ada fitur baru di luar perluasan oracle/mutasi/dokumentasi.
- Tidak dilakukan exhaustive enumeration untuk scope/CFG/loan tanpa batas.
- Tidak dilakukan migrasi jalur produksi.
- Tidak diperiksa metadata Git karena checkout tidak memiliki repository `.git` yang dapat ditemukan.
