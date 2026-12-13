# Unicorn mega-milestone checkpoint

> **Status self-hosting terkini, 2026-12-13:** Tabel dan fase awal di bawah adalah rekaman checkpoint historis. Bootstrap dasar Stage 1→2→3 sekarang terbukti; reproduksi segar menghasilkan LLVM IR Stage 2/3 identik. CLI produksi `vie` dan jalur normal masih Rust, Stage 1 masih memakai bootstrap Rust, dan self-hosting penuh belum selesai. Lihat [`UNICORN-SELF-HOSTING-STAGE2.md`](UNICORN-SELF-HOSTING-STAGE2.md).

## Phase 0 — baseline and repository governance

Baseline date: 2026-12-11. Root commit: `475336f1bdd1aa8c004a589747023e821cc97f5b`. This commit records the workspace as found, plus a protective `.gitignore`; historical audit documents and mutation archives are preserved. It contains 119 files and 29,570 inserted lines. Initial tree was clean after commit; this is a real Git baseline, not a claim that the pre-init workspace came from a clean checkout.

### Repository and artifact audit

- Workspace members: `vie-syntax`, `vie-compiler`, `vie-runtime`, `vie-stdlib`, `vie-build`, and CLI `vie`.
- Build cache `target/`, native build products, local environment files, keys/certificates, and Python caches are ignored.
- Before staging, the source tree was checked for symlinks, common credential/database filenames, and non-text files outside `target/`; none were found. The large manifest is 497,119 bytes and remains tracked as verification data. P2.5/P2.6 mutation archives remain tracked.
- Git author configuration was already set to `ikhfaardiansyah72-create <ikhfaardiansyah72@gmail.com>`; no identity was fabricated.

### Audited production route

`compile()` runs AST signature/type/semantic checks, lowers and verifies HIR, runs Perify on both AST and HIR as a shadow calculation, and returns the AST Perify result. HIR-to-AST adapter reconstruction remains for compatibility; production LLVM generation reads HIR directly. AST and HIR CFG builders differ, but share CFG data structures, verifier, ownership/loan worklist solver and diagnostics. There is no `strict-hir` feature or `hir_production_no_ast` target yet. No promotion is warranted at baseline.

### Baseline evidence

- `cargo test --workspace`: PASS, 106 tests (63 compiler unit, 26 pipeline, 4 build, 2 runtime, 1 stdlib, 10 syntax).
- `cargo fmt --all -- --check`: PASS.
- `cargo clippy --workspace --all-targets`: PASS.
- Earlier Perify evidence: ownership 1,200 CFG / 4 bindings; loan may/must 777 CFG / 3 LoanIds; 77 two-owner cases; 8 joint cleanup CFGs with a bounded path walk; projection enumeration 585 paths / 342,225 pairs; historic 7/7 current cleanup/projection mutants killed. These are inherited, bounded results, not new universal claims.
- Current source-feature subset and exact feature denominator are **not yet frozen**. Existing `VERIFICATION_CONTRACT.toml` is P2.6-oriented and lacks stable feature/test/case/mutation records for this milestone.
- Git baseline commit verified by `git rev-parse`; clean working tree verified immediately after commit. Rust baseline: 1.99.1; Cargo: 1.99.1; host `aarch64-linux-android`.

## Phase progress — snapshot awal sebelum implementasi checkpoint 98b8718 (historical baseline)

| Phase | Status | Checkpoint |
|---|---|---|
| 0. Baseline/governance | PASS | This report and root commit above. |
| 1. Verification contract | IN PROGRESS | Existing contract audited; replacement/extension pending. |
| 2. Perify completeness | NOT STARTED | Preserve proven local reborrow contract; bounded gaps remain. |
| 3. Independent oracle | NOT STARTED | Distinct path oracle exists; shared premises and solver comparison remain. |
| 4. AST/HIR equivalence | NOT STARTED | Existing bounded shadow suite; shared solver. |
| 5. Mutation testing | NOT STARTED | Historical individual inventories preserved. |
| 6. HIR production migration | BLOCKED pending gates | AST is current semantic/Perify decision authority. |
| 7. Strict HIR/no fallback | NOT STARTED | No feature or no-AST target at baseline. |
| 8. Compiler stabilization | NOT STARTED | Baseline gates pass. |
| 9. Self-hosting readiness | NOT STARTED | Requires feature inventory. |
| 10. Multi-target preparation | NOT STARTED | Android AArch64 host baseline exists. |
| 11. Final quality gates | NOT STARTED | Rerun after implementation. |
| 12. Final documentation | IN PROGRESS | This living checkpoint is retained and appended by phase. |

## Phase 1 — verification contract

Status: **PARTIAL IMPLEMENTED**. `VERIFICATION_CONTRACT.toml` is v2 and retains all P2.6 root fields/history. The additive contract freezes 45 AST/HIR structural units and records stable feature IDs, linked tests, case sets, expected/actual values, evidence, status, six gate rows, and all 44 individually recorded mutation rows. `tests/differential/build_mega_contract.py` deterministically rebuilds the additive inventory from archived result files; `validate_mega_contract.py` checks IDs, evidence paths, denominators, case totals, mutation totals and gate IDs. Both legacy contract/manifest validators still pass.

Baseline measured case groups: 777 loan CFG states, 182 linear semantics cases, 10 reborrow cases, 19 pipeline borrowing cases, 9 pipeline cleanup cases (997 manifest rows). Oracle subset is 969. Feature representation audit maps 45/45 structural units; lower tests remain aggregate. Stored mutation evidence has 44 KILLED rows, but a fresh combined rerun remains pending. Cleanup/place combined configurations are only 8 joint hand-authored CFGs against the 200 threshold. 12 direct-loan expected diagnostic codes differ from current generic production code while accept/reject decision parity holds; recorded as diagnostic variance, not AST/HIR mismatch.

Gate snapshot: lowering structural mapping PASS; oracle/mutations PARTIAL pending fresh rerun and independence limits; bounded source equivalence PASS for current corpus; cleanup/place PARTIAL (combined denominator below 200); final quality-gate rerun pending; no-fallback BLOCKED (no strict feature/test). Overall contract status remains `PARTIAL`; denominator was not reduced.

## Mega milestone implementation checkpoint — 2026-12-11

Bagian phase awal di atas dipertahankan sebagai rekaman kondisi sebelum implementasi. Hasil terbaru pada tabel dan bagian berikutnya menggantikannya untuk status saat ini; angka historis tidak ditimpa.

| Phase | Status | Current evidence / remaining limit |
|---|---|---|
| 0. Baseline/governance | PASS | Baseline/root, phase 0, and contract commits recorded above; repo was initialized during this work, no upstream clean checkout claimed. |
| 1. Verification contract | PARTIAL | v2 contract has 45 feature records, 997 manifest rows, 1,309 oracle evidence count, 45 mutation records, six gates and 16 cleanup/place categories. Structural feature mappings are aggregate, not one isolated test per feature. |
| 2. Perify completion | PARTIAL | Added 340 individual owner/root-place/loan outcomes; fixed move-then-borrow false acceptance; 8 cleanup CFG remain bounded; Struct field read/write paths now reach AST/HIR Perify CFG while field-level loans and partial moves remain unsupported. |
| 3. Independent oracle | PARTIAL | Path/sequence reference implementation and own state; no production transfer call. Shared language contract/solver comparison premises remain; bounded domain does not prove universal completeness. |
| 4. AST/HIR equivalence | PARTIAL | 997 manifest cases validated; 27 pipeline tests; 12 old diagnostic-code variances resolved by source-location priority. Zero unexplained mismatch/false acceptance/false rejection in recorded corpus only. |
| 5. Mutation testing | PARTIAL | 45/45 mutants rerun on current compiler source after backend reproducibility fix: 18 baseline, 10 place, 9 reborrow, 8 cleanup; 45 KILLED, 0 SURVIVED/INVALID/EQUIVALENT/HARNESS_ERROR. P2.5/P2.6 archives retained. |
| 6. HIR production migration | BLOCKED | Default `compile()` still selects AST semantic and Perify decisions. No promotion. |
| 7. Strict HIR/no fallback | PARTIAL | `strict-hir` wired through compiler and CLI; AST semantic checker, AST Perify entry/CFG builder, and shadow comparator are cfg-excluded. Strict test runs parse→HIR verifier/Perify→HIR fold→LLVM→native. Shared solver/frontend and AST compatibility code remain compiled; strict mode is opt-in, not production default. |
| 8. Compiler stabilization | PARTIAL | Default workspace, fmt, clippy pass; strict native and Android host smoke pass. Broader malformed-input fuzzing, dependency/security review, and HIR-default CLI compatibility are open. |
| 9. Self-host readiness (snapshot checkpoint) | PARTIAL | Pada snapshot tersebut belum ada self-build; lihat koreksi 2026-12-13 di awal dokumen. Bootstrap dasar kini terbukti, tetapi full self-hosting belum selesai. |
| 10. Multi-target | PARTIAL | Android AArch64 host smoke only. Other architecture/OS triples, ABI, linker and runtime portability are not verified. |
| 11. Final quality gates | PASS_HOST | `cargo test --workspace`: 112; strict workspace tests: 44; fmt/clippy and strict clippy pass; oracle/contract/source audits pass; `vie doctor` + sample run pass on Android AArch64 host. No cross-target smoke claim. |
| 12. Final documentation | PASS | Purpose, contract, Perify reports, strict mode, stabilization, self-host, multi-target, reproducibility and checkpoint updated/created. Historical audit docs retained and current updates appended. |

### Recorded outcomes

- HIR structural lowering map: 45/45 (100% mapping; tests remain aggregate).
- Oracle: 1,309 total counted evidence cases; latest individually generated combined subset 340/340 (60 accept, 280 reject). Cleanup CFG: 8; projection pairs are internal-only, prior bound 342,225.
- Shadow: 997 manifest cases; 27 pipeline tests. Within recorded corpus: 0 unexplained mismatch, 0 false acceptance, 0 false rejection.
- Mutation: contract has 45 unique mutants freshly rerun on current compiler source: 18 MUT + 10 PRM + 9 RSM + 8 PCM; all 45 KILLED, no other categories.
- Workspace: 112 lulus; fmt/clippy lulus. Strict HIR check/test lulus. Regresi native borrowing lulus. Smoke host Android AArch64 lulus; cross-target build TIDAK DIJALANKAN.
- Reproduksi final pada 2026-12-11: `cargo test --workspace` 112/112; `cargo test --workspace --no-default-features --features strict-hir` 44/44; kedua mode Clippy, format check, oracle case runner (340), manifest/contract validators, serta strict-HIR call-path audit lulus.
- Git HEAD before this implementation batch was `47aa5887d3c3dcbdb25f6c30ac7d914a8505f1e6`; this is not the final checkpoint commit hash. No external clean checkout claimed.

### Final decision

**Mega milestone status: PARTIAL. HIR promotion: NOT PROMOTED.** The primary blocker is that normal production still returns AST semantic/Perify decisions; strict HIR is opt-in. Additional promotion blockers: bounded oracle/grammar gaps remain; shared solver and semantic-contract premises limit oracle independence; AST compatibility code remains compiled in strict mode; source-level projections remain unsupported; repeated clean-build/cross-target evidence is absent. Rust bootstrap and AST frontend/reference remain intact.

### Next required milestone

Continue the source/grammar coverage defined by accepted language RFCs, route the default compiler to HIR only after decision parity and diagnostics gates hold, isolate the remaining AST compatibility code, then repeat all gates from a documented clean clone and test Android cross-target plus other target triples.

Implementation checkpoint commit: `98b87188918cae854bb96b42dc3303ecdea76402`. Git working tree was clean immediately after this commit. The phase 0 baseline commit remains `475336f1bdd1aa8c004a589747023e821cc97f5b`.
