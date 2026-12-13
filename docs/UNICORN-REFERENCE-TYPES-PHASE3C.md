# Unicorn Phase 3C — Reference Return & Lifetime Origin Relation

**Status: PARTIAL.** Phase 3C implements and tests an explicit symbolic return-origin resolver, but reference return is not enabled in AST or strict-HIR and there is no native executable evidence for it. The release criterion is therefore not met. Enabling pointer return without transferring the originating loan through caller CFG would be unsound.

## Audit and working tree

Read Phase 3A and 3B reports, `reference.rs`, AST/HIR signature and call validation, HIR verification, Perify AST/HIR CFG lowering, and native AST/HIR call/return lowering. The starting working tree contained extensive modified and untracked work, including the Phase 3A/3B implementation, recovery artifacts, runtime/toolchain work, and tests. No existing change was reset, cleaned, stashed, or overwritten. The only source change for this partial Phase 3C attempt is the symbolic origin resolver and its unit test in `crates/vie-compiler/src/reference.rs`; this report is new.

## What changed

`ReturnOrigin` records the index of the parameter supplying a function's reference result and that parameter's symbolic signature region. `resolve_return_origin` resolves a reference result only when its region matches exactly one reference parameter; it rejects a missing match, duplicate matching regions, and non-reference results. Its unit test proves selection of the second reference parameter rather than assuming parameter zero, and checks missing, ambiguous, and non-reference cases.

This resolver is currently a tested semantic building block. It is not wired into AST checking, strict-HIR verification, Perify, or code generation. No source syntax or public grammar was changed.

## Why return is still gated

AST signature validation in `lib.rs` and strict-HIR validation in `hir.rs` still reject reference results with `VUE-REF-003`. The callee native backend could return the existing pointer ABI, but that alone does not prove the caller's lifetime.

At a call site, the compiler needs to instantiate the result origin from the selected actual argument and transfer or parent the caller's loan to the returned binding. The current local-reference lowering only creates a loan for a direct borrow expression. Perify cleanup ends active loans at scope/return boundaries and has no return-origin transfer edge; simply allowing a `ptr` result would let the original reference binding end while an alias still exists. There is also no CFG relation keeping the owner alive across the returned alias, branch joins, loops, or nested calls. Thus shared/exclusive aliasing, owner moves, and use-after-owner-scope cannot yet be proved for returned values.

Returning a borrow of a local owner must remain rejected. So must an origin that cannot be mapped to exactly one valid parameter/source. The resolver helps distinguish multiple formal parameters, but it does not prove caller loan liveness.

## AST, HIR, ABI, grammar

No changes were made to AST or HIR types, lowering, verifier, Perify, or native ABI. Existing parameter references still use the Phase 3B pointer ABI and its existing restrictions. Reference return remains rejected before codegen in both AST and strict-HIR. No syntax was introduced; current parser limitations remain unchanged.

The minimum internal support needed before enabling return includes: storing an explicit return-origin relation in function signatures; checking every return path against that relation; instantiating the selected actual argument's origin at calls; preserving that origin as a child/alias loan in AST and strict-HIR CFG analysis; preventing owner moves and premature loan cleanup while returned references are live; and verifying exact referent/kind compatibility. Nested call results must propagate the selected origin transitively. These changes do not require a public grammar change if initially represented only in AST/HIR fixtures.

## Tests, oracle, and mutation testing

Added one resolver-focused unit test. Existing Phase 3A/3B tests continue to cover reference parameters, local borrows, owner moves, branch/loop joins, projections, nested parameter forwarding, and native pointer aliasing. They do not test return references and are not counted as Phase 3C return coverage.

The existing Perify ownership oracle does not model return-origin transfer. `resolve_return_origin` has a small unit oracle for exact region-to-parameter mapping, but there is no end-to-end reference return/lifetime oracle. A reference-specific mutation harness was not created or run. No KILLED, SURVIVED, or INVALID mutant counts are claimed.

## Validation run

| Command | Result |
|---|---|
| `cargo fmt --all -- --check` | Passed |
| `cargo test -p vie-compiler reference:: -- --nocapture` | 11 passed |
| `cargo test -p vie-compiler perify:: -- --nocapture` | Passed (50 tests; existing Perify suite) |
| `cargo test -p vie-compiler --test pipeline -- --nocapture` | 49 passed |
| `cargo test -p vie-compiler --test ast_struct_codegen -- --nocapture` | 20 passed |
| `cargo test -p vie-compiler --no-default-features --features strict-hir --test hir_production_no_ast -- --nocapture` | 44 passed |
| `cargo clippy -p vie-compiler --all-targets -- -D warnings` | Passed |
| `cargo test --workspace` and `cargo test --workspace --no-default-features --features strict-hir` | Passed |
| `cargo clippy --workspace --all-targets -- -D warnings` | Passed |
| AST/strict-HIR native reference-return executable cases | Not implemented; not run |
| Reference-return oracle and mutation harness | Not implemented; not run |

## Remaining limits and decision

There is no shared or exclusive reference return, no returned alias usable at the caller, no nested return-origin propagation, and no lifetime proof for return aliases. The origin helper is not yet consumed by production compiler paths. The ABI and grammar remain unchanged. Because the native executable requirement and sound origin/lifetime checks are unmet, **Phase 3C is PARTIAL**, not PASS. No claim is made that every requested validation passed or that mutation testing succeeded.
