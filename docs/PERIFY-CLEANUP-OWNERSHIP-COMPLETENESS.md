# Perify cleanup ownership coverage

Date: 2026-12-11. **PARTIAL**: bounded CFG evidence, not proof for all source CFGs.

Eight joint ownership+loan fixtures supplement eight historical loan-only fixtures. They cover nested scope, child/parent cleanup, nested return, break/continue, different branch cleanup, branch move and ownership merge, loop-local loan, and intentionally invalid parent-before-child exit. Every node compares ownership (`Alive`, `Moved`, `MaybeMoved`) and loan may/must; suspension is independently projected from parent-child records. Loan may is union across paths; loan must is intersection.

The invalid fixture ends with active loan sets `{}` and `{1}` and must reject with `VUE-CFG-026`; valid exits have no active loan. Cleanup does not restore moved ownership. Review also found ordinary root-scope fallthrough emitted no `EndLoan` in either AST or HIR CFG. Both builders now emit it; an exit invariant rejects any reachable may-active loan at `ExitBlock`. Unit/source tests verify cleanup and deliberately removed cleanup.

Bound: `3*|V|` edges. Latest eight-graph run: 81 explored prefixes, 22 completed paths, 2 depth-pruned, 0 unreachable nodes, maximum depth 21; 233,280 candidate node-state combinations, 233,229 unobserved. Pruned loop histories are not proof of unreachable behavior. Current solver represents may/must loans and derives suspension via parent metadata; escaping/reference-return features are outside the audited language subset. **PARTIAL**.
