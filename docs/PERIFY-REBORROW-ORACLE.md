# Perify independent reborrow oracle

Date: 2026-12-11. Current status: **PASS for the documented bounded local-loan contract; PARTIAL for general language coverage**.

The reference `RefLoanModel` stores its own owner/borrower IDs, place paths, parent links, loan kinds, and `Active/Suspended/Ended` states. Its expected access rule follows the via-loan ancestry and independently excludes ancestors from unrelated conflict checks. It does not call `LoanRegistry::check_access` to calculate expected results. The CFG oracle separately enumerates paths/projected may-must states; AST/HIR CFG diagnostics still share the production solver.

## Contract matrix evidence

The explicit rule table and code/test evidence live in `PERIFY-REBORROW-SEMANTICS.md`. Direct tests now cover shared→shared, shared→exclusive rejection, exclusive→shared, exclusive→exclusive, child access while the parent is suspended, direct parent rejection, sibling children, nested children, child termination, staged parent recovery, wrong borrower identity, and invalid termination order. Source tests cover actual grammar cases and HIR shadow comparison.

## Discrepancy reconciliation

Historical review evidence recorded a disagreement: reference allowed a read through active child `L1`, but `LoanRegistry::check_access` rejected it while scanning suspended exclusive ancestor `L0`. `PERIFY-REBORROW-DISCREPANCY.md` preserves the minimal state, root cause, pre-fix behavior, and resolution. The current registry now skips ancestors of the selected active `via` loan only in its conflict scan. Passing a suspended parent itself as `via` remains rejected. The AST CFG had already accepted child reads and rejected parent reads, so no AST production decision changed.

## Scope limits

The current subset has local binding borrowers, static LoanIds at creation sites, no reference return/parameter/escape or loan assignment, and only bounded nested reborrow tests. Suspension is not an explicit third state in the CFG may/must lattice; diagnostics derive it from active child IDs and parent links. The oracle is independent in representation and path enumeration but shares the documented language contract and bounded premises. It does not prove all CFG histories or all future reference features.
