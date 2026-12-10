# Perify independent oracle: scope and limits

Date: 2026-12-11. **PARTIAL**: distinct bounded algorithm, not an independent language specification.

Reference CFG oracle enumerates concrete paths and projects states at each node instead of running the production worklist fixed point. Ownership states are absent/Alive/Moved; join preserves a common state and otherwise yields `MaybeMoved`. Loan may is path union; must is path intersection. Events transfer sequentially along each path. Shared semantic premises include move/create/end events, local reborrow contract, scopes and conservative place overlap. Reborrow uses separate reference records: an active child suspends exclusive parent; parent recovery follows last child end; parent-before-child end is rejected. This is a stated contract, not independently discovered semantics, and the oracle does not call `LoanRegistry::check_access`.

Bounded evidence: ownership 1,200 CFG/4 bindings; loan may/must 777 CFG/3 IDs; multi-loan 255 CFG/3 IDs; two-owner 77 cases; 182 linear sequences; 10 reborrow cases; place 585 paths/342,225 pairs; eight joint cleanup CFGs plus eight historical loan-only. Cleanup limit `3*|V|`: 81 prefixes, 22 complete, 2 pruned, 0 unreachable, max depth 21; 233,280 candidate node-states and 233,229 unobserved.

Production and oracle share CFG/event/contract premises. AST/HIR differential shares solver and diagnostics. Tests can find builder and many transfer errors but not shared solver bugs or wrong common contract assumptions. Audit fixed Field/Tuple expected-result error. No full-completeness claim; unbounded loops, escaping/dynamic loans and broader grammar remain gaps.
