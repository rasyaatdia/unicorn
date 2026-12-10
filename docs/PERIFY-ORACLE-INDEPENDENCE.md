# Perify reference oracle independence

Date: 2026-12-11. Status: **PARTIAL**. The path oracle added in this milestone uses concrete-path enumeration and projection, distinct from Perify's worklist fixed-point implementation. It covers ownership and loan activity together for bounded cleanup CFGs. It is not a complete independent formalization of all Perify semantics.

## Contract shared with Perify

These are the reference assumptions for the audited subset. They are explicit here so a solver mismatch can be classified against a language/compiler contract rather than copied code:

- A parameter starts `Alive`; a local becomes `Alive` on `Declare`.
- A move changes only an `Alive` binding to `Moved`; the bounded oracle records a move event and span. The analyzer separately diagnoses illegal moves/uses.
- At a control-flow merge, ownership is projected from concrete reachable path states: identical states remain identical; `Alive` mixed with `Moved` becomes `MaybeMoved`; `Moved` on every path remains `Moved`.
- Active loan may-state is the union of loans active on any incoming path; definitely-active is the intersection across incoming paths.
- Creating a loan adds its ID to the path's active set. Ending a loan removes only that ID. Lexical cleanup is represented as an ordered sequence of end events; a child is ended before its parent.
- The cleanup path oracle does not validate borrow conflicts, place overlap, reborrow eligibility, parent suspension, or diagnostics. It checks state flow only. Those rules need separate semantic-model tests.
- Return/break/continue are represented by the resulting CFG routes and cleanup events. The graph oracle does not independently parse lexical scope or prove that the builder emitted the right cleanup event; source shadow tests cover that boundary.

## Independent algorithm and representation

The new oracle enumerates bounded concrete paths. Each path carries an owner map and a concrete active-loan set. It records states on arrival and after events at every node, then projects the states at that node. It does not use production `StatusBlock`, `LoanFlow`, `join_predecessors`, `join_loan_flows`, or worklist requeue logic. Total path depth has the explicit cap `3 * |V|` edges; all loop cleanup examples close their local loans before the back edge.

This gives an independent check of transfer ordering, join projection, and convergence behavior within the bounded graphs. The implementation still has correlated risk from the shared contract above, graph/event definitions hand-authored to match production CFG conventions, and the same Rust test environment. The older sweep oracle remains a different implementation style but has closer structural similarity to the production dataflow equations.

## Evidence matrix

| Evidence | Independent from solver? | Checks | Limits |
|---|---|---|---|
| Concrete-path cleanup oracle | Yes, algorithm and state representation | Ownership Alive/Moved/MaybeMoved and loan may/must before/after every node | Eight hand-authored graphs; bounded loop visits; no conflict diagnostics |
| Existing ownership sweep oracle | Partly | Ownership input/output on 1,200 bounded CFGs | Its join/transfer equations mirror solver rules |
| Existing loan sweep oracle | Partly | Loan may/must input/output on 777 CFGs | Same event semantics and may/must contract |
| AST/HIR differential | No for solver correctness | Builder, trace, diagnostics, decisions | Both paths use the common solver/diagnostic engine |
| Source regressions | Independent input form, shared semantics | Accepted/rejected programs, cleanup scenarios | Not a reference ownership model |

## Reproduction

Run `cargo test -p vie-compiler --lib independent_cleanup_ownership_and_loan_path_oracle_checks_every_node`. The current tested set is eight cleanup CFGs and checks both analyses on every node. See `PERIFY-CLEANUP-OWNERSHIP.md` for topologies and results.

## Residual work

A separate model is still needed for owner/place conflict filtering and reborrow validity/suspension. Add generated bounded CFGs only after expected transitions are specified independently. Do not call this oracle a full semantic oracle or use it to justify production migration by itself.
