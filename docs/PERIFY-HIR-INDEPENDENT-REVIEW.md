# Perify HIR independent review and evidence reconciliation

Review date: 2026-12-10. Result: **PARTIAL** for testing readiness; **PARTIAL / not production-ready** for HIR.

## Evidence reviewed

Reviewed `PERIFY-MULTI-BINDING-CHECKPOINT.md`, this readiness record, `PERIFY-HIR-SHADOW.md`, `PERIFY-MULTI-BINDING-ORACLE.md`, `loan_oracle.rs`, `tests/pipeline.rs`, mutation runners and inventories including `HIR_MULTI_BINDING_MUTATION_RESULTS.toml`, `HIR_MUTATION_RESULTS.toml`, `P2.6_MUTATION_RERUN.toml`, and verification reports. Baseline workspace test, format, clippy and Android smoke commands were rerun on this workspace.

## Four distinct evidence types

1. **Independent reference model (bounded, partial independence).** Ownership and loan reference states use separate Rust enums/integer sets, and loan fixed points use whole-graph sweeps rather than production worklists. The equations and transfer rules are still manually equivalent to solver rules: may is union, must is intersection, create adds, end removes. The model shares graph shape, event vocabulary, loan ordering, and expected semantic assumptions with the implementation. It can detect worklist/fixed-point implementation errors, but can reproduce a mistaken rule or incorrect generated CFG expectation. The two-owner model separately tracks owner identity and parent links, but encodes the same intended conflict rules by hand.
2. **AST/HIR differential tests.** Compare acceptance, diagnostic code/location, CFG traces and states for 11 programs / 12 functions in the multi-binding matrix. AST and HIR use separate CFG builders but share the production solver and diagnostics. Therefore they detect lowering/builder divergence, not common solver errors.
3. **Shared solver tests.** CFG oracle comparisons and direct Perify tests exercise the common production solver. They check algorithmic behavior within their input domain; these are not an independent semantic implementation.
4. **Source-level regression tests.** Pipeline/native tests verify language examples and runtime outcomes. They do not independently establish reference ownership/loan semantics.

## Cleanup and multi-binding oracle audit

The eight cleanup CFGs have explicit topology and expected incoming/outgoing may/must states asserted at merge/exit points. They are hand-authored examples, not a bounded cleanup generator. Their state model tracks loans only; it does **not** track ownership (Live/Moved/MaybeMoved), scope stacks, source-level binding cleanup, or accept/reject reasons. Some graph labels (return/break/continue) are represented by edge shapes, not by distinct CFG terminator semantics. Thus the older claim that every cleanup case has expected ownership state is unsupported. Treat the eight as loan-flow examples, not full cleanup oracle coverage.

The 777 multi-loan graphs reuse three loan IDs with a fixed synthetic metadata table; generated events create/end IDs. The oracle checks may/must flow, not owner/place conflict filtering, mutable/shared access, or parent suspension. The 77 two-owner cases provide a separate semantic model for root operations on two owners; they are not the same thing as the 777 CFG cases. The model contains hand-coded assumptions (including parent validity and conflict exemptions), so it is independent in implementation structure but not independent of the specification interpretation.

## Historical mutation reconciliation

The checkpoint's 9/9 statement refers to the HMM inventory/runner only. Historical `HIR_MUTATION_RESULTS.toml` and `P2.6_MUTATION_RERUN.toml` contain failures in `bounded_cfgs_match_independent_whole_graph_oracle`, including DIFF-CFG-001 (production `None` versus reference empty state) and DIFF-CFG-269 (branch path where one path ends the loan). These failures belong to older loan-flow solver mutants, not HMM-001..009. The inventories identify DIFF-CFG-001 as the loop/worklist requeue mutant (HPM-011 / MUT-016) and DIFF-CFG-269 as the may-join mutant (HPM-012 / MUT-015). Their failures are expected kills of deliberately broken solver implementations: the baseline model expects reachable propagation at CFG-001 and union-based may state at CFG-269. Thus the historical failure is not a baseline oracle defect or a source-level HIR mismatch. A current unmutated `cargo test --workspace` passes. The historical mutant failures remain valid evidence for those older mutants, separately from HMM.

The original HMM runner writes directly to `HIR_MULTI_BINDING_MUTATION_RESULTS.toml` and truncates evidence to its final 350 output characters. It labels any noncompile test failure as KILLED, without requiring the target test to have run or to have failed at an assertion. The original runner was executed during this review and rewrote that result file with the same aggregate status; its prior exact evidence bytes are therefore not preserved in this checkout. This is a provenance limitation. The new reconciliation runner classifies only a single executed failing target assertion as KILLED. A safer reconciliation runner now writes a separate dated file and records target-test execution, assertion failure, and excerpts per mutant. Do not treat the old aggregate as the authoritative per-mutant audit.

## Counts and current workspace result

- Ownership CFG: 1,200 (4 binding states, bounded sequence length ≤3).
- Loan may/must CFG: 777 (3 loan IDs, bounded sequence length ≤3).
- Cleanup CFG: 8 hand-authored loan-flow examples.
- Two-owner semantic cases: 77.
- Multi-binding AST/HIR shadow: 11 programs / 12 functions.
- Current source shadow mismatch / false acceptance / false rejection: 0 / 0 / 0 for the recorded matrix. This is bounded and shares the solver.
- Current baseline `cargo test --workspace`: 94 passed, 0 failed.
- `cargo fmt --all -- --check`: passed. `cargo clippy --workspace --all-targets`: passed.
- Android AArch64 smoke `cargo run -q -p vie -- run contoh/halo.un`: passed (`Halo dari Unicorn`, `16`).

See `HIR_MULTI_BINDING_MUTATION_RECONCILIATION-2026-12-10.toml` for per-mutant rerun outcomes.

## Remaining risks and next milestone

Do not promote HIR to production. First review each old DIFF-CFG discrepancy against a written semantic contract; then fix the oracle or production solver only under a separately audited task. Expand cleanup expected states to include ownership and source-level terminators, and validate generated CFGs against independent hand-computed cases. Improve mutant runner classification and preserve raw logs/checksums. Add more owner/place conflict and multi-level reborrow cases. Keep AST authoritative until these risks and a separate migration review are closed.
