# Perify reborrow semantics contract

Date: 2026-12-11. Scope: the current local-binding borrow subset. This is an explicit contract derived from the compiler's existing source tests and CFG rules; Unicorn has no separate normative borrowing specification yet. It does not claim semantics for escaping references, reference parameters/returns, assignment of loans, or dynamic per-iteration loan identities.

## Contract

| Operation / state | Result | Rule and evidence |
|---|---|---|
| Shared borrow of an available place | ACCEPT | Multiple shared loans may coexist on overlapping places. `LoanRegistry::borrow`; `multiple_shared_allowed_but_exclusive_conflicts`; `shared_loans_coexist_and_exclusive_reborrow_restores_parent`. |
| Exclusive borrow of an available place | ACCEPT | A mutable owner may be exclusively borrowed when no conflicting overlapping loan is active. Existing exclusive borrower read/write test and native borrow regression. |
| Shared and exclusive loan on the same overlapping place | REJECT | Any active overlapping exclusive loan conflicts with another new loan. `LoanRegistry::borrow`; source diagnostic `VUE-LOAN-010`. Disjoint places/owners do not conflict. |
| Shared reborrow from shared parent | ACCEPT | Parent borrower must own the child; the parent remains Active, and shared reads through either active borrower are allowed. `reborrow_kind_matrix_accepts_and_rejects_by_parent_kind`; `shared_parent_and_shared_child_allow_reading_both_borrowers`. |
| Exclusive reborrow from shared parent | REJECT | Exclusive capability cannot be derived from a shared loan. `LoanRegistry::borrow`; `VUE-LOAN-018`; direct kind matrix. |
| Shared reborrow from exclusive parent | ACCEPT | Parent becomes Suspended while child is active. The active child may read; the parent may not be used directly. `reborrow_parent_suspension_and_native_exclusive_alias`; minimal registry regression. |
| Exclusive reborrow from exclusive parent | ACCEPT | Parent becomes Suspended; child may read/write. Direct parent access remains rejected. `exclusive_child_suspends_and_restores_parent`; `reborrow_kind_matrix_accepts_and_rejects_by_parent_kind`. |
| Parent suspended while a conflicting child is active | Parent access REJECT | Suspension blocks access through that parent even for reads; production CFG emits `VUE-LOAN-020`. |
| Read through active child while parent is Suspended | ACCEPT | Access through the active child uses its authority; its ancestor chain is not rechecked as independent loans. Confirmed by accepted source/native test and production CFG diagnostics. |
| Write through shared child | REJECT | Shared capability cannot write (`VUE-LOAN-013`). Write through active exclusive child is ACCEPT. |
| Access through a different, unrelated active loan | REJECT if overlapping conflict; ACCEPT if disjoint or compatible shared read | The `via` identity exempts only itself and its ancestors; unrelated loans still participate in overlap/conflict checks. `LoanRegistry::check_access`; place and multi-owner tests. |
| End child | ACCEPT when child is active and has no active descendants | The child becomes Ended; parent-child identity is retained. Parent recovers only when no conflicting child remains. `LoanRegistry::end`; sibling and nested matrix tests. |
| End one of multiple shared children under exclusive parent | ACCEPT; parent remains Suspended until the final relevant child ends | `shared_sibling_reborrows_keep_parent_suspended_until_all_children_end`. |
| End parent before active child | REJECT | `VUE-LOAN-019`; `parent_child_relationship_requires_correct_owner_and_cleanup_order`. |
| Nested reborrow | ACCEPT when each parent is active/definite and ownership/place relation is valid | Each child suspends its parent when required. Ending grandchild recovers child first; ending child then recovers root. Direct nested registry and independent model tests. |
| Invalid parent, wrong borrower-owner relation, ended/suspended parent, or shared-to-exclusive escalation | REJECT | Checked in `LoanRegistry::borrow`, AST CFG `VUE-LOAN-021`/`VUE-LOAN-018`, and direct contract tests. |
| Lexical scope exit / return / break / continue with nested loans | ACCEPT only when generated cleanup ends children before parents | HIR builder emits implicit loan ends in descending LoanId order. `nested_scope_cleanup_ends_reborrow_child_before_parent` and cleanup CFG/shadow matrices. |

## Evidence and authority

Relevant source rules are in `crates/vie-compiler/src/perify/loan.rs` (`borrow`, `check_access`, `end`), AST CFG construction and `diagnostics_loans` in `crates/vie-compiler/src/perify.rs`, and HIR cleanup in `crates/vie-compiler/src/perify/hir.rs`. The independent reference uses separate `RefLoanModel` and path/place records in `loan_oracle.rs`; it does not call registry access logic to determine its expected outcome.

The source-level AST pipeline is authoritative today. The HIR shadow uses the same CFG diagnostics implementation, so AST/HIR agreement is a builder differential, not two independent semantic engines. The tests establish this bounded local-loan contract; they do not establish semantics for features the grammar/type model does not represent.
