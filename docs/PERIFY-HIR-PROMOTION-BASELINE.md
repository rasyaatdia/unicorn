# Perify HIR promotion milestone baseline

Baseline captured before implementation changes for the mega milestone, 2026-12-11. This records the prior checkpoint as found; it does not imply promotion readiness.

## Evidence read

Reviewed the Perify readiness, shadow, cleanup, independent review, reproducibility, multi-binding, place conflict, reborrow semantics/discrepancy, mutation inventory, P2.5/P2.6 verification/review reports, and `PERIFY-HIR-CHECKPOINT.md`. Inspected AST and HIR CFG builders, common solver/diagnostics, `LoanRegistry`, place representation, compiler entry pipeline, public HIR verifier, and workspace regression tests/runners.

## Baseline decisions

- Production Perify decision is still AST: `compile()` performs AST semantic/Perify checks and returns the AST result; HIR Perify is evaluated as shadow evidence. `IrModule` retains an AST compatibility representation reconstructed from HIR, while native LLVM generation reads HIR directly. Therefore the compiler already has HIR code generation, but not HIR Perify as the production decision authority.
- AST and HIR have independent CFG builders but share CFG representation, verifier, ownership/loan worklist solver, and diagnostic implementation. Existing differential tests can detect builder divergence, not a shared solver defect.
- The previous reborrow contract for local borrowers is explicit and tested. The helper discrepancy was fixed in `LoanRegistry::check_access`; active-child access skips its ancestor loans in the unrelated-conflict scan, while using the suspended parent directly is rejected. Future escaping references, reference parameters/returns, assignment of loan values, and dynamic loan instances are outside the contract.
- Ownership enumerator reports 1,200 bounded CFGs / four bindings; may/must enumerator reports 777 bounded CFGs / three IDs; two-owner model reports 77 cases. Cleanup inventory has eight legacy loan-only CFGs and eight newer joint ownership/loan graphs. The latter are hand-authored and bounded to `3*|V|`; its recorded run was 76 prefixes, 21 completed paths, two pruned prefixes, zero unreachable nodes.
- The place model supports internal projections (`Field`, tuple index, constant/dynamic index, dereference), but current Unicorn source grammar/AST/HIR Perify lowering accepts borrow places as direct bindings. Nested projection behavior is therefore internal-model coverage, not language or production coverage. No grammar syntax is inferred here.
- The source-level AST/HIR differential is bounded; the latest preceding checkpoint reported ten new programs/eleven function analyses with no mismatch, false acceptance, or false rejection. Aggregate historical shadow-suite counts differ by checkpoint and are not asserted as one verified total in this baseline.
- Latest preceding workspace checkpoint reported 101 passing tests, fmt/clippy pass, and a successful Android AArch64-host smoke. The current mega milestone will rerun gates after its changes.
- Reborrow semantics mutation final inventory had nine KILLED and no other categories; earlier attempts remain separately recorded. P2.5/P2.6 archives are historical and are not replaced.

## Baseline blockers to promotion

1. The production decision remains AST and `compile()` deliberately discards the HIR decision result. No source change in this milestone may promote HIR until all specified gates pass.
2. No source-level place projections exist in the current Perify subset. Internal place tests cannot establish source-language nested projection behavior.
3. Cleanup path model is bounded/hand-authored and does not carry a distinct Active/Suspended state in its path lattice; suspension is modeled in the reborrow oracle and derived in CFG diagnostics.
4. AST/HIR differential shares the solver and is not independent semantic proof. Overall oracle independence is bounded by shared language-contract assumptions and finite domains.
5. The previous suite establishes selected source cases, not all accepted programs. A full current-source feature inventory and reproducible per-feature differential count remain necessary for promotion.
6. Git metadata is unavailable at the workspace boundary; no clean checkout, commit identity, or complete historical mutation history can be claimed.

No source, grammar, solver, backend, or production decision was changed before this baseline report was created. Historical artifacts and checkpoint files remain present.

## Baseline source fingerprints

These source hashes were captured before any code changes in this mega milestone. They identify individual files, not a full tree or Git snapshot:

| File | SHA-256 |
|---|---|
| `crates/vie-compiler/src/lib.rs` | `edb0a37b0ab1a301ff25cf2370f5974c0edd0ad675636398aff4edaa082954ef` |
| `crates/vie-compiler/src/perify.rs` | `c4bb3aba27a895276f981823370067ce31317a1e288f63a139eb731cd72fc753` |
| `crates/vie-compiler/src/perify/hir.rs` | `573377c1b1002c8709c0d1fb03ae0e0dbcfde5b24e00af224288fcd7327ca34f` |
| `crates/vie-compiler/src/perify/loan.rs` | `215234895aa337beab404e82386e7dd8c5ef56d79a3ed62f7f723f647564ac09` |
| `crates/vie-compiler/src/perify/loan_oracle.rs` | `bcb5c165ce34cc430e400691e0f3c9a8e0a341c49281791815adcafd0df2e165` |
| `crates/vie-compiler/src/perify/place.rs` | `d758974a9408fed2d902c7ffe8a943024635356c6b74addc36a5105a5c4cbd55` |
| `crates/vie-compiler/tests/pipeline.rs` | `7af9f825305a965fef8b05efa9da444bfad55203d274f4bf89b08bc769004a18` |

Rust/cargo versions and Android AArch64 host are recorded in `PERIFY-HIR-REPRODUCIBILITY.md`. Git metadata was not available; no clean checkout or commit identity is asserted.
