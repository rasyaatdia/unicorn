# Unicorn mega-milestone checkpoint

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

## Phase progress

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
