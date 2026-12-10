# Perify AST/HIR differential report

Date: 2026-12-11. **PARTIAL; zero unexplained mismatches in executed bounded matrices.**

Tracked shadow corpus in prior report: 32 programs/35 function analyses (historic suites may overlap, so these are not added as unique inputs). This milestone adds 4 source programs/6 analyses: root-loan fallthrough plus 3 programs/5 analyses for statements, expressions and control flow. Matrices cover direct multiple bindings/loans, nested lexical cleanup, reborrow, returns, break/continue, branch/loop, move and conflict. Compare acceptance, diagnostic code/location, CFG nodes/edges/events, ownership states and loan may/must. Test assertions report mismatch/false acceptance/false rejection 0/0/0 for covered cases; pipeline suite 26 passed.

AST and HIR builders are separate but share CFG verification, solver and diagnostic implementation. Some HIR lowering/verifier failures return directly, outside ordinary mismatch rows. Nested projections cannot be tested through grammar. Corpus is not exhaustive.
