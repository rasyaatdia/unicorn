# Perify cleanup ownership and loan coverage

Date: 2026-12-11. Status: **PARTIAL**. AST remains authoritative; HIR remains shadow.

## New combined oracle

`independent_cleanup_ownership_and_loan_path_oracle_checks_every_node` adds eight bounded, hand-authored CFG cases. It uses concrete path enumeration (maximum path depth `3 * |V|`) and compares the reference projection with both production analyses at every node: ownership input/output and loan may/must input/output. Ownership assertions normalize source metadata and check the semantic lattice `Alive`, `Moved`, `MaybeMoved`; loan assertions retain exact may and definitely-active sets.

| CFG | Shape/events | Checks emphasized |
|---|---|---|
| nested-scope | linear, create root+child, end child then parent | state after each nested cleanup |
| return-nested | nested route to exit, move local, end loan | cleanup after move and return path |
| branch-move-cleanup-merge | two branch cleanups, move on one path, final cleanup | MaybeMoved merge; may `{0,2}`, must `{}` at merge, empty after final cleanup |
| multiple-owner-loans | two owner roots, move unrelated binding, end loans at distinct cleanup nodes | owner isolation and multiple loans |
| loop-local-cleanup-continue-break | loop header, body-local loan, separate cleanup routes to back edge (continue) and exit (break) | loop fixed point and clean continue/break routes |
| nested-parent-child-multiple-paths | parent, child, unrelated loan, two cleanup branches | child-before-parent cleanup, branch merge |
| move-before-return-cleanup | owner move then loan end on exit route | moved ownership is preserved after cleanup |
| branch-different-cleanup-loop-exit | branch-local end events and shared exit | joins with different active-loan histories |

The pre-existing eight cleanup CFG examples remain in place. Together, the workspace contains **16 hand-authored cleanup CFG examples**; only the eight new joint examples assert ownership and loan state on every node. The legacy eight remain loan-flow-only.

## Differential source coverage

`hir_shadow_cleanup_ownership_multibinding_differential_matrix` adds four source programs / five function analyses:

- nested conditional return while a loan is active;
- two owner loans crossing loop `break` and `continue` routes;
- branch-specific local loans followed by owner writes;
- nested multi-level reborrow with scope cleanup and parent recovery.

It compares the `perify_shadow` report: accept/reject, diagnostic code/location, normalized CFG traces (events, edges, ownership states, loan may/must). In the executed focused run, mismatch, false acceptance, and false rejection were zero.

## Limits

The graph cases prescribe cleanup as explicit end events. They do not prove arbitrary lexical-scope lowering, and break/continue remain represented by their target edges in this CFG test. The source differential cases exercise the actual builders but share the solver. Reborrow conflict legality and owner/place overlap are not covered by the path-state model. The loop bound is explicit and does not imply unbounded loop proof.

## Results

- New joint cleanup CFG: 8, all assertions passed.
- Legacy loan-only cleanup CFG: 8 (existing baseline, still passing in workspace suite).
- New AST/HIR source cleanup programs/functions: 4 / 5, focused differential passed.
- Full workspace quality gates are recorded in `PERIFY-HIR-CHECKPOINT.md` after completion of this milestone.

## Place and reborrow extension (2026-12-11)

The cleanup path inventory runs 8 graphs with depth limit `3 * |V|` edges. Latest observed totals: **76 explored path prefixes, 21 completed entry-to-exit paths, 2 prefixes pruned at the depth bound, 0 unreachable CFG nodes, maximum depth 21**. Against the deliberately broad per-node Cartesian universe (six binding slots × absent/Alive/Moved × three loan-active bits), the runner counted **227,448 candidate node-state combinations**, of which **227,399 were not reached**; 49 distinct combinations were observed. Enumeration stops at a terminal node or depth cap; it does not deduplicate concrete routes. All 39 graph nodes are reachable. “Unreached combinations” counts states in the stated Cartesian upper-bound universe that do not occur on any enumerated route; it is not a count of CFG edges omitted. Deeper loop prefixes beyond the cap are reported separately as pruned prefixes.

The combined cleanup path model carries owner statuses and active loan IDs; synthetic CFG metadata separately associates those IDs with roots and parent links. Parent and child loan end events are ordered and checked across nested-scope and multiple-route CFGs. Place conflict and reborrow validity are checked by a separate reference model, not inferred from the cleanup path-state oracle. See `PERIFY-PLACE-CONFLICT-ORACLE.md` and `PERIFY-REBORROW-ORACLE.md` for conflict and suspension contracts; the path-flow model itself does not enforce borrow validity at each creation point.
