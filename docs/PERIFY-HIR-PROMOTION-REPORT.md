# Perify HIR promotion decision

Date: 2026-12-11. **NOT PROMOTED.** AST remains production authority; HIR remains shadow mode.

Gates are conjunctive. Workspace tests (106), fmt, clippy, native borrow regressions, targeted oracle/differential and 7/7 new mutations pass. Native Android AArch64 host smoke prints `Halo dari Unicorn` and `16`. Promotion is blocked because (1) AST/HIR share solver and diagnostics; (2) oracle and cleanup path enumeration are bounded and share contract premises; (3) nested projections are internal-only, not source grammar features; (4) corpus does not prove all supported programs and zero false accept/reject applies only to tested cases; (5) external API compatibility and clean-checkout reproducibility unavailable because Git metadata is absent; (6) Android test is host smoke, not cross-target build.

Root fallthrough cleanup was fixed in AST and HIR CFG builders and exit invariant tested. Oracle Field/Tuple expectation was corrected. No production AST decision, grammar, LLVM backend or language semantics changed. Workspace quality gates PASS; cleanup/place/oracle/differential PARTIAL; production readiness PARTIAL. Next: supported-source inventory, solver-diverse differential, broader source CFG proof, clean exported-tree reproduction and target-specific Android evidence.
