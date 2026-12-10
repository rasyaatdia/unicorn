# Status Implementasi Unicorn

## Changelog

Histori dokumentasi sebelum hardening ini tidak direkam di changelog. Entri berikut memulai catatan yang dapat dibuktikan.

| Tanggal UTC | Versi/status | Perubahan | Bukti |
|---|---|---|---|
| 2026-12-10 | Perify HIR readiness evidence — PARTIAL | Memperluas shadow suite ke 32 program/35 fungsi; menambah oracle ownership 120 CFG, multi-loan 255 CFG, dan 15 mutation checks (15 killed) | `docs/PERIFY-HIR-READINESS.md`; `tests/differential/HIR_MUTATION_RESULTS.toml` |
| 2026-12-10 | Perify HIR shadow mode | Menambahkan CFG builder HIR independen dari AST, identitas `HirLoanId`, analyzer shadow, normalisasi diagnostic, dan perbandingan event/state CFG untuk 32 program/35 fungsi; oracle fixed-point ownership/loan dan 15 mutant HIR tambahan | `crates/vie-compiler/src/perify/hir.rs`; `docs/PERIFY-HIR-SHADOW.md`; `perify_hir_shadow_matches_ast_oracle_for_loan_and_cfg_matrix` |
| 2026-12-10 | HIR backend correctness | Kedua backend mengevaluasi RHS assignment sekali dan mendukung assignment parameter mutable; differential native suite diperluas menjadi 18 program | `crates/vie-compiler/src/lib.rs`; `crates/vie-compiler/src/llvm_hir.rs`; `crates/vie-compiler/tests/pipeline.rs` |
| 2026-12-10 | HIR-native LLVM codegen — differential-tested | Menambahkan generator LLVM langsung dari HIR, generator AST pembanding, pembangunan executable dari kedua backend, dan matriks differential untuk alur utama | `crates/vie-compiler/src/llvm_hir.rs`; `docs/HIR-LLVM-MATRIX.md`; `differential_backend_ast_dan_hir_mencakup_konstruksi_codegen` |
| 2026-12-10 | HIR v1 — terintegrasi dengan adapter backend | Menambahkan lowering AST→HIR bertipe, ID node/binding, verifier, constant folding HIR, adapter menuju LLVM, dan regresi native | `docs/HIR.md`; `crates/vie-compiler/src/hir.rs`; `hir_mempertahankan_operasi_perify_dan_native_berperilaku_sama` |
| 2026-12-10 | P2.6 verification closure (partial) | Menambahkan direct production loan-checker test untuk 12 mismatch, mutation inventory rerun, transition contract, baseline, reproducibility snapshot, dan self-review | `docs/verification/P2.6_*`; `DIFF-LOAN-001..012`; `P2.6_MUTATION_RERUN.toml` |
| 2026-12-10 | P2.5 verification confidence infrastructure | Menambahkan klasifikasi/trace 12 diagnostic variance, XFAIL/XPASS validator, contract checks, 18 isolated mutants, review template, dan dashboard berbasis hasil | `tests/differential/validate_xfail.py`, `validate_contract.py`, `MUTATION_RESULTS.toml`, `VERIFICATION.md` |
| 2026-12-10 | P2.4 verification documentation hardening | Menambahkan clarity table, contract, failure/limitation records, threat analysis, stable manifest, generator record, validator, dan dashboard dari manifest | `tests/differential/MANIFEST.toml`; `GENERATOR.toml`; `VERIFICATION.md`; validasi dan quality gate pada bagian berikut |


**Blueprint acuan:** 0.5-draft (Unicorn)  
**Sifat:** status aktual, bukan klaim kelengkapan.  
**Pemeriksaan P2.6 terbaru:** baseline sebelum perubahan: 74 tes lulus. Hasil gate setelah perubahan dirinci di bagian P2.6; checkout tidak mempunyai Git metadata.

## Yang berjalan

| Komponen | Keadaan terukur |
|---|---|
| Workspace Cargo | 6 paket Rust, dependency internal saja. |
| Lexer | Keyword inti, identifier ASCII, integer i64 dan literal finite f64 desimal/eksponen, string/escape dasar, operator, komentar satu baris dan source span. |
| Parser/AST | Fungsi, parameter, tipe skalar, binding, assignment, return, if/else, while, break/continue, call, output, dan library chain. |
| Resolver/semantic | Nama fungsi/variabel, signature, duplicate name, entry point, scope dasar dan konteks loop. Import lokal `.un` dimuat rekursif di dalam root source; `mtk` dan `streaming` dikenali sebagai builtin. |
| VBM | Memuat `project.vie`, validasi nama/target/mode/output directory, menemukan `src/main.un`, menentukan artifact host dan membersihkan output proyek. Build graph lokal mendukung impor source rekursif; manifest, alias/visibilitas, dan dependency graph package belum lengkap. |
| Type checker | `void/i32/i64/f64/bool/teks`, aritmetika binary64 tanpa integer conversion implicit, ekspresi dasar, panggilan dan argumen, kondisi boolean, mutability dasar. |
| Perify | `crates/vie-compiler/src/perify.rs` membangun CFG eksplisit untuk statement sequential, `jika`, `selama`, `kembalikan`, `hentikan`, dan `lanjutkan`. Verifier memeriksa terminator, target edge, successor/predecessor, serta entry/exit. Solver forward-worklist mencapai fixed point pada CFG terjangkau; join state `Hidup/Dipindah/MungkinDipindah`. BindingId lokal per fungsi membedakan shadowing scope bersarang. Ini CFG subset, bukan CFG semua bahasa atau IR compiler umum. P2.1: event `CreateSharedLoan`, `CreateExclusiveLoan`, `ReborrowPlace`, `EndLoan`, `ReadPlace`, `WritePlace`, dan `MovePlace` masuk CFG. Solver forward fixed-point memakai may-active (union) dan definitely-active (intersection) pada merge. `vakh` mengakhiri LoanId peminjam terkait; loan lokal juga berakhir pada lexical scope normal, return, break, dan continue. Konflik owner access/move, loan overlap, borrower setelah resign, parent suspension, dan loan aktif pada jalur branch diuji. Backend mengarahkan borrower ke storage owner. Place source saat ini hanya binding langsung; field/index/pointer belum ada di grammar/tipe. Lifetime inference penuh, thread, dan FFI belum tersedia. |
| HIR/backend | AST diturunkan ke HIR bertipe dengan identitas node/binding; verifier memeriksa lingkup, tipe, panggilan, return, dan alur terstruktur. Optimasi konstan dan codegen LLVM langsung berjalan pada HIR. Backend AST lama tetap tersedia sebagai pembanding; adapter internal belum dihapus. |
| Optimizer | HIR melipat aritmetika i32/i64, operasi unary/boolean/perbandingan; DCE memangkas ekor setelah terminator lokal. f64 dijalankan native tetapi belum di-fold. |
| Backend/linker | LLVM IR dihasilkan langsung Rust; Clang LLVM backend membuat executable host native. Target triple diambil dari Clang. Tidak ada transpile ke C. |
| CLI | `vie new`, `check/periksa`, `build/bangun`, `run/jalankan`, `clean`, `fmt`, `doc`, `doctor`, `version`; `test` dan `lint` belum tersedia. |
| Pustaka baku | Crate Rust `vie-stdlib` mendaftarkan kontrak dan lowering intrinsik `mtk.tambah/kurang` (i32, wrapping). Stream `vout/verr` dilower langsung ke ABI libc; API umum lainnya belum tersedia. |
| Tes | 75 tes Cargo terbaru: 4 VBM, 47 compiler unit, 13 compiler integration, 2 runtime, 1 pustaka, dan 8 sintaks. Fixture mencakup compile-pass/fail cabang, return, loop, shadowing, fixed-point dan kode diagnostic; native integration menguji output/exit status termasuk break/continue; native tests memeriksa output/exit status. Jalur CLI `new → build → run → clean` juga pernah dijalankan end-to-end. |
| Runtime crate | ABI Rust untuk abort dan alokasi/dealokasi teruji; belum ditautkan ke executable compiler. |

## Belum tersedia

- Lexer Unicode identifier penuh, raw string, komentar blok, recovery multi-error, dan diagnostik source snippet.
- Type alias `angka`, float/unsigned/composite/generic/trait/enum/pattern matching/closure.
- `ceo`, lifetime inference, alias regions, cleanup resource, pointer/unsafe/FFI, data-race/thread/task checking.
- Jaminan return analysis lengkap semua control-flow path dan pemeriksaan overflow/runtime bounds. Deklarasi tanpa initializer tidak didukung sehingga state `Uninitialized` belum menjadi state source-level.
- Typed HIR/MIR/LIR independen dari AST; verifier dominator/CFG/type invariants dan validasi CFG setelah transformasi. CFG Perify hanya subset statement yang saat ini ada.
- `vin`, `vfin`, `vfout`, `vferr`; standard library umum native Unicorn.
- Alias dan visibilitas modul, package `.vmd`, dependency lock/integrity, incremental build, cache dan audit provenance. Manifest `.vie` serta profil debug/release dasar sudah dikenali VBM.
- Object/archive `.v`, debugger VDB, formatter VFM penuh (formatter subset tersedia melalui `vie fmt`), VTS sebagai command pengguna, diagnostics VDI registry, cross compiler VCC, build audit VCA, VPK registry.
- Platform/kernel/UI APIs dan SDK.
- ARM64 host adalah satu-satunya target yang sempat dibuktikan. x86-64 dan cross-target belum diuji.
- Reproducible build dan self-hosting belum tersedia; compiler seluruhnya masih Rust.

## Clarity Layer: status verifikasi Perify

| Area | Status | Bukti | Cakupan | Batasan |
|---|---|---|---|---|
| Loan may/must flow | VERIFIED | `bounded_cfgs_match_independent_whole_graph_oracle`; manifest `DIFF-CFG-001..777` | 777 CFG state comparisons: 259 sequences × 3 templates (linear, diamond, loop) | CFG kecil dengan event alphabet terbatas; bukan semua CFG |
| Borrow decisions linear | PARTIAL | `independent_semantic_oracle_differentially_checks_linear_operations`; `DIFF-LIN-001..182` | 182 event sequences; accept/reject sama; 12 kategori diagnostic berbeda | Hasil model, tidak mencakup seluruh CFG dan cleanup |
| Reborrow/suspension | VERIFIED | `independent_oracle_differentially_checks_reborrow_and_suspension`; `DIFF-REB-001..010` | 10 skenario fixed, termasuk nested exclusive, sibling shared, parent ended/suspended | State internal production tidak dibandingkan per event |
| Pipeline pinjaman/reborrow | VERIFIED | `p24_reborrow_parent_state_and_borrowing_matrix`; `DIFF-PIPE-001..019` | 19 source cases; expected diagnostic diperiksa | Pipeline regression, bukan oracle independen |
| Pipeline cleanup/control flow | VERIFIED | `p24_scope_and_control_flow_cleanup_matrix`; `DIFF-CLEAN-001..009` | 9 source cases untuk branch/scope/return/break/continue/loop | Pipeline regression, bukan differential cleanup model |
| Borrowing fixtures | VERIFIED | `kasus_gagal_memuat_dan_memeriksa_kode_diagnostik`; `kasus_lulus_semantik_branch_loop_dan_scope` di `crates/vie-compiler/tests/pipeline.rs` | Fixture yang terdaftar di kedua test dijalankan melalui `cargo test` | Tidak semua fixture adalah loan-only case |
| Native integration | VERIFIED | `cargo test --workspace`; `pipeline.rs` native executable tests | Native binary dan output pada host yang tersedia | Bukan bukti semua program native benar |
| Android AArch64 smoke | VERIFIED | Manifest execution record; perintah di bagian Tes dan bukti | CLI `check` dan `run` pada host `aarch64-linux-android` | Smoke case terbatas pada contoh yang dicatat |
| Place projection dan unknown overlap | NOT TESTED | `place.rs` memiliki unit tests overlap, tetapi tidak ada case P2.4 di manifest | Tidak ada differential borrowing matrix untuk projection | Place source saat ini hanya binding langsung |
| Escape/lifetime/closure/generic behavior | NOT TESTED | AST/type saat ini tidak memuat closure atau generic lifetime | Tidak tercakup | Fitur belum tersedia; bukan hasil negatif pengujian |

`IMPLEMENTED` menandai artefak atau pemeriksaan yang tersedia, bukan bukti bahwa perilakunya sudah VERIFIED.

## What P2.4 Actually Verifies

Dalam cakupan yang diuji:

- **192 differential event sequences:** 182 linear dan 10 skenario reborrow. ID, expected/observed decision, diagnostic, dan test source tercatat di [`tests/differential/MANIFEST.toml`](../tests/differential/MANIFEST.toml).
- **0 false acceptance** dan **0 false rejection** pada differential model yang dijalankan.
- **12 diagnostic category mismatch** dari 182 linear sequence; semua mempertahankan keputusan accept/reject yang sama.
- **777 CFG state-flow comparisons**, tanpa state mismatch.
- **28 pipeline regression cases** dengan expected diagnostic/decision.
- Seluruh cargo/native tests lulus pada run yang dicatat; Android AArch64 CLI smoke `check` dan `run` juga lulus.

Dashboard berbasis manifest berada di [`VERIFICATION.md`](../VERIFICATION.md). Angka di atas dibatasi ke case yang tercatat dan bukan klaim universal.

## What This Does NOT Prove

P2.4 tidak membuktikan:

- Formal correctness atau formal soundness.
- Kebenaran untuk borrower yang dapat escape.
- Kebenaran untuk semua kemungkinan CFG atau seluruh kombinasi nested branch dan loop.
- Place projection, dynamic place, atau unknown overlap dalam differential oracle.
- Closure capture.
- Generic lifetime.
- Pointer provenance.
- Lifetime inference.
- Kebenaran fitur yang belum tersedia dalam grammar.

## Known Failure Modes

Semua item berikut adalah perilaku historis yang ditemukan sebelum perbaikan; bukan klaim bahwa kegagalan tersebut masih aktif.

| Temuan | Trigger dan perilaku sebelum perbaikan | Perilaku sesudah perbaikan | Bukti regresi | Status |
|---|---|---|---|---|
| Parent ended/tidak definitely active | Reborrow dari parent ended atau yang hanya aktif pada sebagian branch pernah lolos karena creation tidak memvalidasi status parent | Ditolak dengan `VUE-LOAN-021` | `DIFF-REB-007`, `DIFF-PIPE-012`, `DIFF-PIPE-014`; oracle/pipeline test | VERIFIED — diperbaiki |
| Nested exclusive false rejection | Ancestor exclusive di atas parent langsung ikut dianggap loan konflik | Rantai ancestor kini dikecualikan ketika memeriksa child-nya; nested exclusive valid diterima | `DIFF-REB-005`, `DIFF-PIPE-019` | VERIFIED — diperbaiki |
| Shared sibling false rejection | Shared child kedua dari parent exclusive ditolak bersama akses langsung parent | Shared siblings kompatibel dapat hidup bersamaan; akses langsung parent tetap ditolak sampai semua child relevan berakhir | `DIFF-REB-002`, `DIFF-PIPE-013`, `shared_sibling_reborrows_keep_parent_suspended_until_all_children_end` | VERIFIED — diperbaiki |
| Akses di API `LoanRegistry` | Registry lama mengizinkan access melalui loan suspended/ended, Move melalui exclusive borrower, dan owner read yang konflik saat parent suspended | API menolak operasi tersebut dan mempertahankan parent suspension sampai semua child berakhir | `suspended_ended_and_moved_through_borrowers_are_rejected`, `shared_sibling_reborrows_keep_parent_suspended_until_all_children_end` di `loan.rs` | VERIFIED — diperbaiki; registry bukan jalur CFG compiler utama |
| Diagnostic Move-then-use | Model loan melaporkan `VUE-LOAN-014/015`, tetapi front-end lebih dahulu melaporkan `VUE-PERIFY-001` setelah Move | Keputusan accept/reject tetap sama; urutan/kategori diagnosis masih berbeda | 12 case `DIFF-LIN-*` dengan status PARTIAL di manifest | PARTIAL — konsistensi diagnostic belum disamakan; bukan false acceptance |

## Known Limitations

| Batasan | Klasifikasi | Dampak yang diketahui |
|---|---|---|
| Borrower escape, generic lifetime, closure capture, pointer provenance, lifetime inference | Fitur belum tersedia | Perilaku tidak dapat diverifikasi; tidak ada kesimpulan tentang implementasi masa depan |
| Differential cleanup atas CFG return/break/continue/branch | Tersedia di compiler, belum diuji memadai secara independen | Saat ini hanya pipeline regression yang memeriksa cleanup; risiko di luar case tersebut UNKNOWN |
| State production per event dibandingkan dengan state semantik model | Belum dibandingkan langsung pada P2.4 | P2.4 membandingkan keputusan dan diagnostic; state-flow P2.3 membandingkan may/must pada block masuk |
| Place projection dan unknown overlap | Ada model overlap test di `place.rs`, tetapi bukan source-level P2.4 differential coverage | Expected conservative rejection tidak dihitung di hasil 192 sequence; cakupan UNKNOWN |
| Static `LoanId` per creation site | Asumsi desain subset sekarang | Aman hanya dalam batas borrower tidak escape/ditugaskan ulang dan lexical cleanup sebelum back-edge; perubahan asumsi mewajibkan audit ulang. Risiko di luar subset UNKNOWN |
| Batas kedalaman nested reborrow pada oracle | Model differential menguji hingga dua edge reborrow (root → child → grandchild) | Perilaku untuk nesting lebih dalam belum diverifikasi; tidak berarti grammar menetapkan batas tersebut |

Tidak ada severity Low/Medium/High yang ditetapkan karena pengujian ini tidak mengukur tingkat risiko tersebut.

## P2.4 Verification Contract

Kontrak ini membatasi interpretasi hasil P2.4; kontrak ini bukan bukti formal soundness.

| Kondisi | Bukti implementasi | Test pendukung | Ruang lingkup |
|---|---|---|---|
| Borrower dibuat sebagai binding lokal dari ekspresi borrow langsung | `PembentukCfg::lower_statement` hanya membentuk loan dari `Stmt::Let`; `lower_expr` menolak borrow expression yang tidak disimpan langsung | `borrow_surface_compiles_and_runs_natively`; P2.4 matrix `DIFF-PIPE-*` | Grammar/type saat ini; tidak ada reference type untuk parameter/return |
| Satu `LoanId` statis untuk setiap creation site AST | `LoanId(self.cfg.loans.len())` saat lowering `Stmt::Let`; borrower terikat ke `BindingId` | `DIFF-CFG-*`, `loan_can_end_before_owner_access_and_loop_local_loan_is_closed` | Batas model: dynamic instance per iterasi tidak diidentifikasi satu per satu |
| Borrower tidak dapat escape atau ditugaskan ulang sebagai loan | Pembuatan borrower dan `borrower_loans` hanya dibentuk saat deklarasi; assignment tidak membuat/mengganti loan | pipeline pass/fail dan grammar `Expr`/`Stmt` di `vie-syntax/src/lib.rs` | Fitur reference return/parameter dan assignment loan tidak tersedia saat ini |
| Source place tidak memiliki projection dinamis | Lowering loan membuat `Place { binding, projections: Vec::new() }` | Matriks source P2.4 hanya memakai binding langsung; `place.rs` overlap tests terpisah | Proyeksi di `place.rs` adalah model internal/test; bukan bukti source-level projection |
| Loan lexical ditutup pada scope normal, return, break, dan continue | `emit_scope_ends` dipanggil pada scope exit, return, break, continue; endings diurutkan dengan `LoanId` terbalik | `p24_scope_and_control_flow_cleanup_matrix`, `DIFF-CLEAN-001..009`; existing `loan_can_end_before_owner_access_and_loop_local_loan_is_closed` | Diuji melalui pipeline regression, bukan oracle CFG independen |
| CFG loop P2.3 terdiri dari template loop tetap dan sequence hingga 3 event | `bounded_cfgs_match_independent_whole_graph_oracle`; template adjacency ada di `GENERATOR.toml` | `DIFF-CFG-519..777` untuk template loop | Generator CFG, bukan semua CFG source |
| Nested reborrow scenario mencapai dua child edges | Kasus `DIFF-REB-005` membentuk root → child → grandchild | `independent_oracle_differentially_checks_reborrow_and_suspension` | Kedalaman ini hanya batas skenario yang diuji, bukan grammar |
| Closure capture dan generic lifetime tidak tersedia dalam AST/type saat ini | `Expr` dan `Type` di `vie-syntax/src/lib.rs` tidak memiliki varian closure/generic lifetime | Tidak ada test; fitur belum tersedia | NOT TESTED; hasil P2.4 tidak berlaku untuk fitur tersebut |

Jika fitur baru melanggar salah satu asumsi kontrak ini, hasil verifikasi P2.4 tidak otomatis berlaku untuk fitur tersebut. Analisis dan pengujian ulang wajib dilakukan.

## Threats to Validity

1. **Oracle bias — belum diatasi sepenuhnya.** Kode dan state oracle berbeda dari compiler, tetapi keduanya memakai asumsi desain yang sama tentang shared/exclusive, borrower, dan parent-child. Kesamaan asumsi dapat menyembunyikan kesalahan spesifikasi.
2. **Bounded coverage — ancaman aktif.** Sequence linear maksimal dua event setelah initial loan, 10 scenario reborrow, dan tiga template CFG kecil tidak mencakup semua program atau ordering.
3. **Grammar completeness — fitur tak tersedia tidak teruji.** Closure, generic lifetime, pointer provenance, escape, dan lifetime inference tidak direpresentasikan oleh grammar/type saat ini.
4. **Mutation sensitivity — PARTIAL.** P2.5 membunuh 18/18 mutant manual di area borrowing yang dipilih. Set terbatas ini belum mengukur sensitivitas terhadap seluruh perubahan rule yang mungkin.
5. **Independent review — UNKNOWN.** Tidak ada catatan review independen atas oracle atau manifest; hasil tidak boleh dibaca sebagai persetujuan reviewer eksternal.
6. **Diagnostic ordering — ditemukan.** Front-end dapat mengeluarkan move diagnostic lebih dahulu daripada borrowing diagnostic; keputusan tetap sama dalam 12 kasus, tetapi tracing diagnostic menjadi kurang seragam.

## Next Steps dan Decision Points

| Decision | PIC | Target Stage | Blocks | Status |
|---|---|---|---|---|
| Samakan urutan/kategori 12 diagnostic Move-then-use | TBD | P2 verification follow-up | Peningkatan konsistensi diagnosis; tidak terbukti memblokir keputusan safety | PARTIAL |
| Tetapkan single source of truth untuk aturan borrowing dan oracle | TBD | Sebelum perluasan borrowing | Mengurangi oracle/spec drift; blocker confidence untuk perubahan semantik | UNKNOWN |
| Perluas differential coverage ke CFG cleanup dan nested branch/loop | TBD | P2 verification follow-up | Blocker peningkatan confidence, bukan klaim blocker rilis | PARTIAL |
| Evaluasi property-based generator setelah exhaustive bounded model | TBD | P2 verification follow-up | Peningkatan confidence | UNKNOWN |
| Perluas mutation testing untuk rule dan jalur yang belum dimutasi | TBD | P2 follow-up | Peningkatan confidence; set manual saat ini terbatas | PARTIAL |
| Audit ulang `LoanId` sebelum borrower escape atau lifetime inference | TBD | Sebelum fitur escape/lifetime | Blocker pengembangan fitur tersebut | NOT TESTED |
| Audit closure capture sebelum closure dapat menangkap borrower | TBD | Sebelum closure capture mendukung borrow | Blocker pengembangan fitur tersebut | NOT TESTED |

PIC dan target tanggal tidak ditetapkan; tidak ada deadline kalender yang diasumsikan.


## P2.5 Verification Confidence & Enforcement

Status di bagian ini merangkum bukti terbaru yang dihasilkan pada P2.5; lihat dashboard untuk hasil gate aktual. Perubahan P2.5 tidak mengubah grammar atau algoritma CFG production borrow checker. Dua regression test pada `loan.rs` menutup sensitivitas test API registry lama terhadap reborrow dari parent ended dan Move melalui exclusive borrower.

- **Mismatch traceability — VERIFIED:** 12 case individual dalam `MANIFEST.toml`, classification `KNOWN_DIAGNOSTIC_VARIANCE`; expected `VUE-LOAN-014/015`, observed `VUE-PERIFY-001`, source pattern/test/rationale tersimpan. Semua expected dan observed decision `reject`; XFAIL=0, XPASS=0.
- **Mutation testing — VERIFIED dalam set mutant manual:** 18 mutant source yang hanya diterapkan di workspace temp; 18 KILLED, 0 SURVIVED, 0 INVALID, 0 EQUIVALENT; score 18/18. Set ini tidak mengukur seluruh kemungkinan perubahan aturan.
- **Contract enforcement — IMPLEMENTED:** `VERIFICATION_CONTRACT.toml` dan `validate_contract.py` memeriksa deklarasi AST/lowering serta batas CFG. Tidak ditemukan workflow GitHub Actions; enforcement saat ini lokal/manual dan belum mencegah merge otomatis.
- **Git reproducibility — UNKNOWN:** checkout ini tidak memiliki `.git` dan Git discovery berhenti pada filesystem boundary; tidak ada branch/commit/working tree untuk mengaitkan hasil. Tidak dilakukan inisialisasi repository. Rekomendasi: maintainer menghubungkan checkout ke repository Git yang sudah ditetapkan, lalu rerun verifikasi dan simpan hash full/short.
- **Cool-down review — NOT TESTED:** `docs/reviews/P2.5-self-review.md` adalah template kosong, bukan hasil review. Review date menunggu commit plus masa 48 jam.

### Known mutation survivors

Tidak ada survivor di 18 mutant manual yang valid. Semua dieksekusi pada salinan sementara; source workspace dikembalikan setelah setiap mutasi. Hasil rinci dan bukti failure tersimpan per ID di `tests/differential/MUTATION_RESULTS.toml`. Mutation score tidak menghitung INVALID/EQUIVALENT; keduanya saat ini nol.

### P2.5 enforcement limits

Kontrak memeriksa source-level anchors AST dan lowering tiap kali validator dijalankan. Karena tidak ada workflow CI atau Git metadata, pemeriksaan perubahan sensitif belum otomatis diwajibkan oleh CI. Menambahkan fitur pembatal kontrak mewajibkan review kontrak, oracle, manifest, dashboard, mutation set, dan quality gates terkait.

## P2.6 Verification Closure — PARTIAL

P2.6 memperluas verifikasi dan mempertahankan record P2.5. Tidak ada perubahan grammar atau algoritma production borrow checker; perubahan Rust hanya test harness langsung. Hasil pengujian tetap bounded, bukan formal verification.

- **Independent loan checker — VERIFIED untuk 12 event sequence:** test memanggil langsung `diagnostics_loans` production, melewati parser, front-end ownership pass, worklist, dan oracle. Semua 12 kasus ditolak dengan target loan diagnostic; lihat `DIFF-LOAN-001..012` dan `docs/verification/P2.6_INDEPENDENT_LOAN_CHECK.md`. Ini bukti fungsi-level atas event model satu block; bukan pengujian ulang seluruh source CFG.
- **P2.5 pipeline variance — PARTIAL:** 12 keputusan pipeline tetap reject dan diagnostic saat ini `VUE-PERIFY-001`; loan checker terisolasi melaporkan `VUE-LOAN-014/015` pada event yang sama. Validator mendukung transisi target dengan WARNING, unexpected diagnostic dengan FAIL, acceptance dengan FAIL_CRITICAL, dan diagnostic yang tak diketahui sebagai UNKNOWN. Ia tidak mengubah manifest otomatis.
- **Mutation inventory — VERIFIED pada record yang tersedia:** P2.5 18 ID dipertahankan; P2.6 mengeksekusi ulang semua 18 dalam workspace sementara, 18 KILLED, 0 SURVIVED/INVALID/EQUIVALENT. Mutation score P2.6 = `18 / (18 + 0)`. Histori mutant yang dibuang sebelum inventory P2.5 tidak tersedia: `UNKNOWN_HISTORY`, bukan nol.
- **Git provenance — PARTIAL:** tidak ada repository Git pada checkout atau parent yang dapat ditemukan. Tidak dibuat repository/commit. Snapshot ber-SHA dibuat dari workspace source yang tersedia; provenance historis tidak diketahui.
- **Self-review — PARTIAL:** self-review penulis tercatat; bukan review independen. Cool-down 48 jam `NOT TESTED` karena tak ada commit.

Harness development juga dicatat: pemanggilan `.as_str()` pada `Diagnostic.kode` gagal compile; percobaan pertama dengan span default salah mengurutkan diagnostic; keduanya diklasifikasi `TEST_HARNESS_INVALID` dan diperbaiki sebelum eksekusi final. Tidak ada perubahan production untuk memperbaiki harness.

### P2.6 Quality gate

Hasil aktual final tercatat di `VERIFICATION.md` dan `docs/verification/P2.6_FINAL_REPORT.md`. Baseline sebelum perubahan tercatat di `docs/verification/P2.6_BASELINE.md`. Snapshot dan keterbatasan provenance tercatat di `docs/verification/P2.6_REPRODUCIBILITY.md`. `cargo test --workspace`: 75 passed; fmt/clippy PASS; pipeline integration 13/13; direct loan checker 12/12; mutation rerun 18/18; Android smoke PASS.

## Tes dan bukti

**Hasil P2.4 sebelumnya:** `cargo test --workspace` pada Android AArch64; 73 lulus, 0 gagal, 0 dilewati. `cargo fmt --all -- --check` dan `cargo clippy --workspace --all-targets -- -D warnings` lulus. Versi: rustc 1.99.1, Clang 21.1.8; triple backend `aarch64-unknown-linux-android24`. Tidak ada metadata Git untuk commit hash. Target triple disematkan eksplisit ke module IR. Smoke test `vie doctor` melaporkan host/triple tersebut; `vie run contoh/modul/main.un` membangun dan menjalankan executable native yang mencetak `42`.

End-to-end menjalankan fungsi Unicorn hasil native dan memeriksa output `42` serta loop `0, 1, 2`, `verr`, nilai `i64`, dan wrapping `i32`. `contoh/halo.un` telah menghasilkan executable yang mencetak `Halo dari Unicorn` dan `16`. Keberhasilan subset ini tidak berarti seluruh fitur blueprint berjalan.

**Quality gate P2.5 terbaru (2026-12-10 UTC):** `cargo test --workspace` PASS, 74 passed/0 failed/0 ignored; mencakup 46 unit `vie-compiler`, 13 pipeline integration, 4 `vie-build`, 8 `vie-syntax`, 2 runtime, 1 stdlib, dan native tests. `cargo fmt --all -- --check` PASS; `cargo clippy --workspace --all-targets -- -D warnings` PASS. Manifest validator, XFAIL validator, contract validator, dan dashboard consistency PASS. Mutation suite PASS 18/18. Host `aarch64-linux-android`; smoke `cargo run -p vie -- check contoh/halo.un` dan `run` PASS, output `Halo dari Unicorn` dan `16`. Tidak ada metadata Git; hasil tidak terikat pada commit hash atau working tree.


## Perluasan oracle multi-binding Perify — 2026-12-10

Implementasi menambahkan model referensi bounded untuk empat BindingId dan tiga LoanId, kasus dua-owner, delapan cleanup CFG eksplisit, source shadow multi-owner, dan mutation suite terpisah. Laporan dan batas domain: `PERIFY-MULTI-BINDING-ORACLE.md`. Jalur produksi tetap AST; kesiapan migrasi HIR masih PARTIAL. Hasil gate akhir harus dibaca dari laporan milestone terbaru setelah semua perintah selesai dijalankan.

## Perify reborrow semantics resolution — 2026-12-11

The reborrow contract for the current local-binding subset is explicitly documented in `PERIFY-REBORROW-SEMANTICS.md`. The historical child-read discrepancy was rooted in `LoanRegistry::check_access` treating an exclusive suspended ancestor as an unrelated overlapping loan when access was via its active child. The helper now excludes that via loan's ancestor chain; the AST CFG decision path already accepted child reads and rejected parent access while suspended. The reproduced helper case, direct/source evidence, and limitations are in `PERIFY-REBORROW-DISCREPANCY.md`. This helper-only repair does not change production AST decisions or HIR shadow status.


## CLI documentation generation (2026-12-11)

`vie doc <SUMBER.un|PROYEK>` kini memuat graph source dengan resolver yang sama seperti `check/build`, memvalidasi graph melalui compiler, dan menghasilkan Markdown signature fungsi ke stdout. Tes CLI mencakup signature dan penolakan compile yang gagal. Cakupan dokumentasi mengikuti tipe parser yang ada; doc-comment, visibility, dan agregat belum didukung. `vie test` dan `vie lint` tetap belum tersedia.


## Scalar `f64` pipeline (2026-12-11)

Lexer/parser menerima literal desimal dan eksponen finite serta tipe `f64`. Type checker/HIR verifier menolak implicit integer conversion; Perify mempertahankan scalar sebagai literal; AST/HIR LLVM backend melower operasi dan stdout/stderr native. `f64` binary64, tidak ada float constant folding, dan belum ada format/conversion stdlib. Native dan AST-HIR differential regression telah ditambahkan. Mutation rerun source setelah ekspansi f64: seluruh 45 KILLED, bukti terbaru `tests/differential/*CURRENT-F64-NAN.toml`.


## CLI test runner (2026-12-11)

`vie test <PROYEK>` mencari `.un` rekursif di `tests/`, compile dan menjalankannya sebagai program native; `vie test <SUMBER.un>` menjalankan satu program. Suite kosong/path tests hilang dan build/runtime nonzero memberikan error. Belum ada assertion maupun test-function syntax, jadi ini smoke-test runner, bukan kerangka unit test penuh. CLI integration test mencakup discovery nested dan empty-suite rejection.


Rerun 45 mutant setelah penambahan CLI runner: MUT 18/18, PRM 10/10, RSM 9/9, PCM 8/8 KILLED. Snapshot: `tests/differential/*CURRENT-VIE-TEST.toml`; denominator tidak berubah. Default workspace 122 test dan strict-HIR workspace 53 test lulus.


## CLI lint (2026-12-11)

`vie lint <SUMBER.un|PROYEK>` saat ini menolak source yang tidak lolos parse, format kanonik, atau semantic compile pada entry/module graph. Belum ada lint rules tambahan (mis. unused binding/style policy). Test CLI menguji lint pass, format failure, dan semantic failure.


Setelah CLI lint: default workspace 123 test dan strict-HIR 54 test lulus; semua 45 mutation KILLED dan validator 997 kasus/kontrak/mega-contract/audit strict HIR lulus. Snapshot rerun: `tests/differential/*CURRENT-VIE-LINT.toml`.


## Unicode scalar `karakter` (2026-12-11)

Lexer/parser menerima literal karakter tunggal termasuk Unicode multibyte dan escape dasar. Tipe `karakter` berfungsi pada parameter, local, return, equality, AST/HIR verifier, Perify scalar leaves, dan backend AST/HIR. `vout`/`verr` menulis UTF-8 melalui helper LLVM native. Tes menguji ASCII, 2/3/4-byte UTF-8, round-trip parser/formatter, karakter malformed, conversion rejection, serta kesetaraan stdout/stderr AST dan HIR.


Setelah karakter diintegrasikan, `cargo test --workspace` lulus 127 test dan strict-HIR lulus 57 test; fmt, Clippy, dan contoh `contoh/karakter.un` pada kedua mode lulus. Rerun terbaru 45 mutation semuanya KILLED; snapshot `tests/differential/*CURRENT-CHARACTER.toml`; validators ownership/corpus tetap lulus.


## Assertion builtin dan executable tests (2026-12-11)

`pastikan(bool)` terintegrasi di type checker, HIR verifier, Perify call argument traversal, dan LLVM AST/HIR. Kondisi false menghasilkan trap dan nonzero termination; nama `pastikan` reserved. Ini memberi assertion nyata pada program `vie test`; assertion message belum diterima dan OS menampilkan crash status, belum diagnostic unit-test terstruktur.


Setelah assertion builtin: `cargo test --workspace` 130 test PASS; strict-HIR 59 PASS; fmt dan Clippy PASS. 45/45 mutant KILLED pada source terkini dengan snapshot `tests/differential/*CURRENT-ASSERTION.toml`; validator 997 cases, contract, mega-contract, dan strict-HIR audit PASS.


## Project formatter (2026-12-11)

`vie fmt <SUMBER.un>` menulis hasil baku ke stdout; `vie fmt <SUMBER.un> --write` mengganti satu file, sedangkan `vie fmt <PROYEK> --write` memformat semua `.un` secara rekursif di `src/`. Seluruh file diparse/format sebelum penulisan dimulai; penggantian file menggunakan temporary sibling dan rename. CLI test memastikan format nested dan malformed source tidak mengubah file yang valid.


Setelah project formatter, `cargo test --workspace` lulus 131 test dan strict-HIR 60 test; fmt, Clippy, dan git diff check lulus. Seluruh mutation 45/45 KILLED; hasil `tests/differential/*CURRENT-FMT.toml`; validators ownership/contract pass.
