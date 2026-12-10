# Perify independent place-conflict oracle

Date: 2026-12-11. Status: **PARTIAL**. The reference model computes its expected overlap/conflict outcome without calling production `overlap` or `LoanRegistry`; the test then differentially checks the production helpers against those expected outcomes.

## Independent place representation

`RefPlace` contains an independent root binding number and a path of `RefProjection` components. It does not reuse production `Place`/`Projection` while deriving results. The model returns `Same`, `Contains`, `Separate`, or `Uncertain`; only after computing the expected answer does the test convert the sample to production place types for comparison.

Reference overlap contract:

- Different roots are separate.
- Equal paths are the same place.
- A strict path prefix contains the nested place.
- Different tuple or constant indices are separate.
- Different fields are uncertain unless explicit layout evidence proves separation.
- Dynamic indices and dereferences are uncertain.
- Unknown/uncertain overlap is treated conservatively as possibly overlapping for borrow conflicts.

The matrix checks equal place, root separation, prefix/nested place, fields with/without proof, tuple indices, constant indices, dynamic indices, and dereference. It also checks the production overlap helper against these independently computed outcomes.

## Conflict and access matrix

The independent loan model applies overlap before borrow-kind rules. Same-place shared/shared is accepted; shared/exclusive and exclusive/exclusive conflict. Different owner roots remain independent. Owner reads coexist with shared loans; owner reads conflict with exclusive loans; writes and moves conflict with overlapping loans. Unrelated-root move is accepted. Borrower access is limited by loan kind and active status. The current grammar exposes binding roots in this area, not tuple/field/index/dereference access paths, so nested-place rows are synthetic model/overlap tests rather than source-level language tests.

## Results and limits

`independent_place_and_reborrow_contract_matrix` compares independent overlap decisions to production `overlap`, and compares borrow/access outcomes for supported cases to `LoanRegistry`. The source matrix `hir_shadow_place_conflict_and_reborrow_source_matrix` tests multiple owners, same-owner loans, exclusive access, unrelated move, and reborrow via the actual parser/AST/HIR pipeline. The AST/HIR comparison includes decision, diagnostic code and source location, normalized CFG events/edges, ownership, and loan states.

The model does not prove the compiler's layout facts are sound. Field-disjoint proof is supplied as a premise; no Unicorn grammar-level struct field access currently exercises it. Nested projections stay **NOT COVERED at source level**. Arrays with dynamic indices, dereference aliasing, and field layout inference remain future work.

## Reborrow helper differential resolution

The earlier helper mismatch and fix are documented in `PERIFY-REBORROW-DISCREPANCY.md`. `LoanRegistry::check_access` now excludes the active via-loan's ancestors from unrelated conflict checks, agreeing with the independent model and AST source behavior. This change does not alter the independently computed root/projection overlap contract. Nested projections remain synthetic and not covered by grammar-level tests.
