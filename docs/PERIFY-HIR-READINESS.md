# Perify HIR readiness

Date: 2026-12-11. **Perify HIR production readiness: PARTIAL / belum siap produksi.** Perify AST remains the production decision source; HIR remains shadow-only.

## Decisions by area

| Area | Status | Evidence / limitation |
|---|---|---|
| Reborrow semantic contract | PASS for current local-loan subset | Explicit accept/reject contract with source pipeline, direct helper tests, cleanup order, and historical discrepancy reconciliation in `PERIFY-REBORROW-SEMANTICS.md`. Future escape/return/parameter features are outside scope. |
| Production implementation correctness | PASS for tested current rules; PARTIAL overall | AST CFG already accepts child read and rejects suspended-parent use/end-before-child. `LoanRegistry` helper was fixed to match; CFG suspension remains derived from parent links and bounded may/must state. |
| Independent oracle correctness | PASS for bounded matrix; PARTIAL overall | Independent place/path/reborrow records calculate expected results; 12+ focused transition families. Shared contract assumptions and finite depth remain. |
| Reborrow differential | PASS for covered matrix | Direct model/registry matrix and source-level accepted/rejected cases; source shadow compares AST/HIR diagnostic and CFG/state reports. |
| Mutation testing | PASS for latest recorded inventory | 9/9 targeted reborrow semantics mutants KILLED; first exploratory attempt and its harness/test-selection corrections are retained in separate artifacts. |
| Cleanup ownership coverage | PARTIAL | Eight new joint cleanup CFGs plus eight legacy loan-only CFGs; bounded depth `3*|V|`, 76 prefixes, 21 complete paths, 2 pruned. |
| AST/HIR shadow differential | PASS for bounded source matrices | 10 milestone source programs / 11 functions remain 0 mismatch, false acceptance, false rejection. Shared CFG solver means this is builder differential evidence. |
| Perify HIR production readiness | PARTIAL / not ready | Shared solver, subset-only reference semantics, bounded CFG coverage. No production migration. |

## Counts and gates

- Ownership oracle: 1,200 CFG / four bindings; loan may/must oracle: 777 CFG / three LoanIds; two-owner reference model: 77 cases.
- Cleanup inventory: 16 CFGs (8 joint ownership+loan, 8 legacy loan-only). New bounded traversal: 76 prefixes, 21 completed paths, 2 pruned prefixes, 0 unreachable nodes, max depth 21.
- Source shadow matrices: cleanup 4 programs / 5 functions; place/reborrow 6 programs / 6 functions.
- Reborrow semantics mutation rerun: 9 KILLED, 0 SURVIVED, 0 INVALID, 0 EQUIVALENT, 0 HARNESS_ERROR. Details are individual in the dated TOML artifact.
- Full workspace, formatting, clippy, native borrow regression and Android AArch64 smoke results are in `PERIFY-HIR-CHECKPOINT.md`.

## Boundary

The helper repair does not change AST decision behavior, HIR shadow behavior, grammar, production CFG transfer rules, or LLVM backend. See `PERIFY-REBORROW-SEMANTICS.md` and `PERIFY-REBORROW-DISCREPANCY.md` for the evidence and limits.

## Mega-milestone review update (2026-12-11)

Latest workspace run: 106 tests pass (63 compiler unit, 26 pipeline, 4 build, 2 runtime, 1 stdlib, 10 syntax); fmt and clippy pass; explicit native borrow regressions and Android AArch64 host smoke pass. Root fallthrough cleanup now emits `EndLoan` in both CFG builders and reachable exit rejects active may-loans. Joint cleanup oracle: 8 graphs, bounded at `3*|V|`, 81 prefixes / 22 complete / 2 pruned. Internal place enumeration: 585 paths / 342,225 pairs; source nested projection remains unsupported. Seven new cleanup/projection mutants were killed with individual records. Overall status remains **PARTIAL / NOT READY**: solver/diagnostic sharing, finite oracle/differential, source projection gap, and unavailable Git/clean-checkout evidence prevent HIR promotion. See `PERIFY-HIR-PRODUCTION-READINESS.md` and `PERIFY-HIR-PROMOTION-REPORT.md`.
