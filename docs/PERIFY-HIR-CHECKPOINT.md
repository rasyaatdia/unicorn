# Perify place conflict and reborrow oracle checkpoint

Date: 2026-12-11. AST remains the production decision source. HIR remains shadow mode.

## Decisions by area

| Area | Status | Evidence / limitation |
|---|---|---|
| Reborrow semantic contract | **PASS for current local-loan subset** | Explicit accept/reject rules and source/direct-test evidence in `PERIFY-REBORROW-SEMANTICS.md`; future escaping/reference features are out of scope. |
| Production implementation correctness | **PASS for tested contract cases** | AST CFG behavior already matched; `LoanRegistry::check_access` is fixed and has a minimal regression. General behavior remains bounded by current language subset. |
| Independent oracle correctness | **PARTIAL** | Independent data model and expected outcomes pass bounded matrices; shared contract premises and finite path/depth scope remain. |
| Reborrow differential | **PASS for tested matrix** | Direct reference/registry and source AST/HIR comparisons agree on tested acceptance, diagnostics, and state traces. |
| Place conflict oracle | **PARTIAL** | Independent root+projection semantics; nested source projections remain unavailable; field proof is an explicit premise. |
| Cleanup ownership | **PARTIAL** | Eight joint hand-authored cleanup CFGs compare all nodes; explicitly bounded path/state space. |
| AST/HIR differential | **PASS for new bounded cases** | Ten new source programs / eleven analyses across cleanup and place/reborrow matrices; 0 mismatch / false acceptance / false rejection. Shared solver remains. |
| Mutation testing | **PASS for latest recorded inventories** | Place/reborrow inventory 10 KILLED; reborrow semantics inventory 9 KILLED. Historical P2.5/P2.6 archives and rerun remain separate. |
| Overall HIR production readiness | **PARTIAL / not ready** | Common production solver, unsupported nested-place source features, and incomplete general CFG semantics. No production migration. |

## Verified scope

- Existing ownership oracle: 1,200 bounded CFG / four bindings.
- Existing loan-flow oracle: 777 bounded CFG / three IDs.
- Existing two-owner reference model: 77 cases.
- Cleanup loan-only CFGs: 8 legacy.
- Cleanup ownership+loan CFGs: 8 new; totals 16 hand-authored cleanup CFGs.
- Cleanup path bound: `3 * |V|` edges per path.
- Enumeration stats over eight new graphs: **76 explored prefixes; 21 completed entry-to-exit paths; 2 depth-pruned prefixes; 0 unreachable CFG nodes; max depth 21**.
- State-space accounting: six binding slots, each absent/Alive/Moved, and three loan-active bits produce **227,448 candidate node-state combinations** across all nodes; **227,399** were not encountered and 49 were observed. This is a Cartesian upper bound, not a claim that every candidate is semantically constructible.
- New source shadow: cleanup 4 programs/5 functions; place/reborrow 6 programs/6 functions. New matrices each report mismatch/false acceptance/false rejection **0/0/0**.
- P2.5/P2.6 archive rerun: **18 KILLED, 0 SURVIVED, 0 INVALID, 0 EQUIVALENT, 0 HARNESS_ERROR**.
- New place/reborrow mutation rerun: **10 KILLED, 0 SURVIVED, 0 INVALID, 0 EQUIVALENT, 0 HARNESS_ERROR**; individual results in `PERIFY-PLACE-REBORROW-MUTATIONS-2026-12-11-EXPANDED.toml`.
- Reborrow semantics final mutation rerun: **9 KILLED, 0 SURVIVED, 0 INVALID, 0 EQUIVALENT, 0 HARNESS_ERROR**, individually in `PERIFY-REBORROW-SEMANTICS-MUTATIONS-2026-12-11-FINAL-SHADOW.toml` (SHA-256 `410cdc44873454ddd1af7d011deafb6902117dfa2cfe9e0723ea63ed216c19cc`). Earlier attempts and harness/test-selection corrections remain in separate dated TOML files.

## Quality gates

- `cargo test --workspace`: PASS, 101 tests: 60 compiler unit, 24 pipeline, 4 build, 2 runtime, 1 stdlib, 10 syntax.
- `cargo fmt --all -- --check`: PASS.
- `cargo clippy --workspace --all-targets`: PASS.
- Independent place/reborrow oracle, cleanup oracle, and source shadow tests: focused runs PASS.
- P2.5/P2.6 mutation rerun and place/reborrow mutations: separate dated results; historical archives unchanged.
- Native borrow regressions: included in pipeline/workspace.
- Android AArch64 smoke: PASS on current Linux/aarch64 Android host: `cargo run -q -p vie -- run contoh/halo.un` printed `Halo dari Unicorn` and `16`.

## Difference from production and residual risk

The reference model uses its own root/path representation and explicit reborrow records. It does not call production overlap or `LoanRegistry` to derive expected outcomes. The previous child-read helper discrepancy was resolved: access through active child now skips its suspended ancestors during unrelated-conflict checks, while direct access through the suspended parent remains rejected. Cleanup path enumeration uses explicit concrete states and projects them at nodes rather than worklist joins. AST/HIR still share CFG solver and diagnostics.

Nested fields/tuple/array/deref are synthetic overlap examples, not grammar-level tests. Reborrow rule assumptions remain an explicit language contract, and CFG flow only carries active may/must loan IDs; it does not carry suspension as a third dataflow state. The bounded tests cannot establish all branch/loop reborrow histories.

## Deliverables and changed files

Created: `PERIFY-REBORROW-SEMANTICS.md`, `PERIFY-REBORROW-DISCREPANCY.md`, `PERIFY-REBORROW-SEMANTICS-MUTATIONS-2026-12-11-FINAL-SHADOW.toml`, and `perify_reborrow_semantics_mutation_suite.py`.

Updated: `PERIFY-REBORROW-ORACLE.md`, `PERIFY-PLACE-CONFLICT-ORACLE.md`, `PERIFY-HIR-SHADOW.md`, `PERIFY-HIR-READINESS.md`, this checkpoint, `loan.rs`, `loan_oracle.rs`, `pipeline.rs`, and `STATUS.md`. Initial and intermediate mutation result artifacts were preserved separately; P2.5/P2.6 archives were not touched.

P2.5/P2.6 archival results were not modified. Git metadata is unavailable; no commit or clean-checkout claim is made. AST production decisions, grammar, production solver behavior, and LLVM backend were not changed.

## Reproducibility and audit caveats

- Toolchain: rustc 1.99.1 (58cf8f9c3, 2026-10-13); cargo 1.99.1 (5f94df478, 2026-08-27). Target host: Linux localhost, Android 12 kernel, aarch64.
- Git metadata is unavailable at the workspace boundary (`git rev-parse` and `git status` fail); no commit hash, clean checkout, or clean-worktree claim is made.
- Historical archive hashes unchanged: P2.5 `MUTATION_RESULTS.toml` SHA-256 `3cce704a92c4917dcc7b43076aadc1a1716894385a49be3dcbc87bafa582f511`; P2.6 `P2.6_MUTATION_RERUN.toml` SHA-256 `851733120478d433124e537b7c9607e3d23a2910502098f7929c7d3f1fc3127c`. Earlier place/reborrow inventory SHA-256 `6c11ef41c337b3a1ac8d4f84a5e261e799a98800f479eab98488e8b3dc4198e8`; this milestone's final reborrow inventory SHA-256 is listed above.
- Oracle independence is bounded: contract assumptions are explicit; reference path/place/reborrow data structures and enumeration differ. The resolved registry discrepancy and its minimal reproduction are preserved in `PERIFY-REBORROW-DISCREPANCY.md`.


## Reborrow semantics resolution update (2026-12-11)

Contract and root-cause detail: `PERIFY-REBORROW-SEMANTICS.md` and `PERIFY-REBORROW-DISCREPANCY.md`. The helper conflict scan skips the active `via` loan and its ancestors; a suspended parent passed directly remains rejected. AST CFG behavior was already consistent with this contract. New direct kind/identity/cleanup tests and one nested-scope native regression were added. The bounded oracle and source shadow remain distinct evidence; no AST production decision changed. Reborrow mutation totals are reported in the final per-mutant artifact.

### Final quality gate results for reborrow resolution

- `cargo test --workspace`: PASS, 101 tests (60 compiler unit, 24 pipeline, 4 build, 2 runtime, 1 stdlib, 10 syntax).
- `cargo fmt --all -- --check`: PASS.
- `cargo clippy --workspace --all-targets`: PASS.
- Reborrow direct tests, AST/HIR shadow differential, native borrow regression, and Android AArch64 smoke: PASS; exact commands/artifact hash are listed in `PERIFY-REBORROW-DISCREPANCY.md` and final inventory report.

## Mega milestone: HIR production readiness audit (2026-12-11)

The preceding checkpoint above is retained verbatim as historical evidence. This section records the subsequent run and decision.

- Decision: **NOT PROMOTED**. AST remains the production Perify authority; HIR remains shadow mode.
- Source changes: root-scope fallthrough now emits `EndLoan` in both AST/HIR CFG builders; exit invariant `VUE-CFG-026` rejects a may-active loan at reachable exit; independent cleanup projection tracks suspension and terminal loan paths; cleanup graph exit selection fixed; Field/Tuple place-oracle relation corrected to `Uncertain`; additional source shadow matrix and regressions added.
- Oracle counts: ownership 1,200 CFG/4 bindings; loan may/must 777 CFG/3 loan IDs; multi-loan 255 CFG/3; two-owner 77 cases; 182 linear sequences; 10 reborrow cases; eight joint ownership+loan cleanup CFGs plus eight legacy loan-only; place 585 paths / 342,225 pairs.
- Cleanup bounded run: limit `3*|V|`, 81 prefixes, 22 completed paths, 2 pruned prefixes, 0 unreachable nodes, maximum path depth 21, 233,280 candidate node-state combinations, 233,229 unobserved.
- Shadow: preceding tracked corpus 32 programs/35 function analyses; current addition 4 programs/6 analyses. These counts are not claimed as unique if historical matrices overlap. Covered matrices report 0 mismatch, 0 false acceptance, 0 false rejection. Pipeline integration suite 26/26 passed.
- Mutation: new individual-result cleanup/projection run 7 KILLED / 0 SURVIVED / 0 INVALID / 0 EQUIVALENT / 0 HARNESS_ERROR. Separate historical inventories remain: recorded P2.5/P2.6 rerun 18 KILLED; place/reborrow 10 KILLED; reborrow semantics 9 KILLED. No historical archive overwritten. Current new artifact SHA-256 `92f0082700039d9978f522e293d243658d8dfade2911da71f453f4e50f8d1579`.
- Quality gates: `cargo test --workspace` PASS, 106 total (63 compiler unit, 26 pipeline, 4 build, 2 runtime, 1 stdlib, 10 syntax); `cargo fmt --all -- --check` PASS; `cargo clippy --workspace --all-targets` PASS; native borrow tests PASS; Android AArch64 native-host smoke `cargo run -q -p vie -- run contoh/halo.un` PASS with output `Halo dari Unicorn` and `16`.
- Reproducibility: rustc 1.99.1, cargo 1.99.1, host `aarch64-linux-android` on Linux/Android 12. Git metadata unavailable; no clean checkout/commit assertion. Android cross-target build not run.
- New reports: `PERIFY-CLEANUP-OWNERSHIP-COMPLETENESS.md`, `PERIFY-PLACE-CONFLICT-COMPLETENESS.md`, `PERIFY-NESTED-PROJECTION.md`, `PERIFY-INDEPENDENT-ORACLE-COMPLETENESS.md`, `PERIFY-AST-HIR-DIFFERENTIAL.md`, `PERIFY-MUTATION-INVENTORY.md`, `PERIFY-HIR-PRODUCTION-READINESS.md`, `PERIFY-HIR-PROMOTION-REPORT.md`.
- Readiness: quality gates PASS; cleanup/place/oracle/differential PARTIAL; HIR production readiness PARTIAL / NOT READY. Shared solver/diagnostics, bounded path/oracle space, source projection gap, finite differential corpus, and lack of clean-checkout provenance prevent promotion.
