# Perify reborrow discrepancy investigation

Date: 2026-12-11. Status: **RESOLVED for the current local-loan subset**.

## Minimal reproduction

State: exclusive loan `L0` from owner `B0` to borrower `B1`; shared child `L1` from owner `B1` to borrower `B2`, with `L1.parent = L0` and the same place.

Expected contract: `B1` is suspended; read via `L0` is rejected; read via active `L1` is accepted; read through the original owner is rejected while the exclusive loan tree is active.

- Before fix, `independent_place_and_reborrow_contract_matrix` explicitly asserted that the reference accepted read via `L1` while `LoanRegistry::check_access(..., Some(L1))` rejected it.
- The same production CFG behavior already accepted `vout(child)` in `reborrow_parent_suspension_and_native_exclusive_alias` and shadow matrix source cases, while rejecting direct parent use (`VUE-LOAN-020`) and parent termination before child (`VUE-LOAN-019`).
- The isolated regression now lives in `suspended_ended_and_moved_through_borrowers_are_rejected`; it asserts child read succeeds, parent read fails, and move through child fails.

## Root cause

`LoanRegistry::check_access` correctly validated the `via` loan as Active and rejected a `via` loan whose own state was Suspended or Ended. Its later conflict loop skipped only the loan whose ID equaled `via`. It then encountered the suspended exclusive parent as though it were an unrelated active conflict and rejected the child read. Suspension itself was correct; parent-child identity was present; the access check failed to use that identity when filtering conflicts.

The independent model's expected result was not overly permissive for this case: the existing AST CFG behavior and source tests independently show that read through the child is allowed. `LoanRegistry` is documented in its module as a test/helper API rather than the production CFG path.

## Fix and reproducibility

`check_access` now walks the `via` loan's parent chain and excludes those ancestors from the subsequent unrelated-loan conflict scan. It still rejects a suspended loan when that loan itself is passed as `via`, and it still checks every non-ancestor overlapping loan. The model remains a separate path-based contract model; it does not call this ancestry walk.

Reproduce with:

```sh
cargo test -p vie-compiler --lib suspended_ended_and_moved_through_borrowers_are_rejected
cargo test -p vie-compiler --lib independent_place_and_reborrow_contract_matrix
cargo test -p vie-compiler reborrow_kind_matrix_accepts_and_rejects_by_parent_kind
cargo test -p vie-compiler parent_child_relationship_requires_correct_owner_and_cleanup_order
cargo test -p vie-compiler --test pipeline reborrow_parent_suspension_and_native_exclusive_alias
cargo test -p vie-compiler --test pipeline nested_scope_cleanup_ends_reborrow_child_before_parent
```

The helper fix does not change AST CFG decisions, grammar, ownership diagnostics, HIR shadow mode, or LLVM behavior. Full quality gate evidence is recorded in `PERIFY-HIR-CHECKPOINT.md`.

## Final verification record

Executed on 2026-12-11 with rustc 1.99.1, cargo 1.99.1, Linux Android 12 aarch64:

- Minimal registry test and independent model test: PASS.
- `cargo test --workspace`: PASS, 101 tests (60 compiler unit, 24 pipeline, 4 build, 2 runtime, 1 stdlib, 10 syntax).
- `cargo fmt --all -- --check`: PASS.
- `cargo clippy --workspace --all-targets`: PASS.
- `reborrow_parent_suspension_and_native_exclusive_alias` and `nested_scope_cleanup_ends_reborrow_child_before_parent`: PASS inside workspace pipeline tests; native borrow regressions PASS.
- AST/HIR shadow matrices, including `hir_shadow_place_conflict_and_reborrow_source_matrix` and `hir_shadow_cleanup_ownership_multibinding_differential_matrix`: PASS inside workspace suite.
- Android AArch64 smoke `cargo run -q -p vie -- run contoh/halo.un`: PASS; output `Halo dari Unicorn` and `16`.

The final reborrow mutation inventory has denominator 9: 9 KILLED, 0 SURVIVED, 0 INVALID, 0 EQUIVALENT, 0 HARNESS_ERROR. Individual mutant command, exit status, assertion and output are retained in `tests/differential/PERIFY-REBORROW-SEMANTICS-MUTATIONS-2026-12-11-FINAL-SHADOW.toml` (SHA-256 `410cdc44873454ddd1af7d011deafb6902117dfa2cfe9e0723ea63ed216c19cc`). Earlier attempts are not overwritten: initial harness run recorded 6 KILLED / 1 SURVIVED / 0 INVALID / 0 EQUIVALENT / 2 HARNESS_ERROR; an intermediate test-selection run recorded 7 KILLED / 2 SURVIVED. The survivors exposed a non-isolated escalation test and mutation targets that exercised native AST only instead of HIR shadow. The corrected final run isolated the shared-parent case and targets the shadow cleanup matrix.
