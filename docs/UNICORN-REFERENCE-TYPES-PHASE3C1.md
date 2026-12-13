# Unicorn Phase 3C.1 — End-to-End Reference Return

**Status: PASS for the implemented subset.** Shared and exclusive references can be returned directly from one matching reference parameter, assigned to a caller local, and used as aliases of the original owner. AST and strict-HIR reject unproven origins before native code generation. Native executables prove aliasing in both paths.

## Scope and syntax

Implemented only a direct identity return from one reference parameter. The result must match that parameter's reference kind, referent type, and symbolic signature region. Every return path must return the same parameter binding directly. A caller can bind a returned reference locally. Returning a local owner borrow, returning a different parameter on one branch, or returning a value of a mismatched type is rejected.

No public grammar or syntax was changed. Existing internal AST/HIR fixtures express reference types and dereference operations; this does not claim that the parser accepts public reference syntax. Struct storage, local-owner escape, multiple possible origins, and full lifetime inference remain unsupported.

## Origin and provenance model

The Phase 3C `resolve_return_origin` helper is now used by production checking and lowering. It resolves the result's symbolic `RegionId` to exactly one formal reference parameter. AST signature validation additionally requires identical kind/referent/region and checks every return expression against that parameter name. Strict-HIR independently resolves the origin from its function signature and verifies every return against the corresponding `BindingId`; it does not call the AST semantic analyzer or AST Perify CFG builder.

At a call, AST Perify uses the signature's selected parameter index and the actual reference argument binding. HIR lowering instantiates the call result's region from that argument; HIR verification recomputes and checks the same instantiation from the callee signature and HIR arguments. A returned local binding keeps this region as its provenance and is added as another alias of the caller's existing Perify loan. It does not create a new unrelated loan or copy the referent.

## Perify lifetime constraints

AST and HIR Perify now associate the chain `argument loan -> parameter -> returned call result -> caller binding` with the original loan identity. Nested identity calls preserve the same relation. Shared aliases continue to block owner mutation; exclusive aliases continue to block owner reads, writes, and moves. An explicit end of one alias does not end the shared underlying loan while another alias remains in scope. CFG scope cleanup deduplicates aliases and ends the loan only when no alias remains outside the exiting scopes.

The implementation deliberately uses conservative lexical lifetime. If both the original reference local and its returned alias are live, the owner remains borrowed until both have ended or their containing scope exits. It does not implement last-use inference.

## Native ABI

The existing Phase 3B reference parameter ABI remains a native pointer. Reference return uses the same pointer representation. AST and strict-HIR type/provenance checks and Perify validation occur before LLVM emission; the pointer itself is not used as lifetime evidence. The returned value is the parameter pointer, so the backend does not copy the referent.

Executable assertions:

- AST LLVM backend and HIR LLVM backend: exclusive parameter return, caller stores the returned reference, writes `42` through it, and reads `42` from the original owner.
- AST LLVM backend and HIR LLVM backend: shared reference return reads `41` through the returned alias and then reads `41` from the original owner after the loan scope ends.
- Strict-HIR native backend: the same exclusive write-through and shared read cases run with `module.functions` empty, proving that the AST adapter is not used for code generation.
- AST and HIR native tests also return the second of two reference parameters and prove that only that parameter's owner changes.
- Nested caller bindings perform repeated identity returns and preserve the exclusive loan through both calls.

## Tests and rejection cases

Added AST pipeline tests for shared/exclusive return, native owner aliasing, nested calls, second-parameter origin, scope release, owner read/write/move rejection, local-owner escape, branch-dependent origins, and kind/referent mismatch. Added strict-HIR native tests for both reference kinds plus bad origin, local-owner escape, path-dependent origin, forged result region, and owner access while the returned loan is active.

Final targeted results:

| Validation | Result |
|---|---|
| Reference-return AST pipeline tests | 5 passed |
| Reference-return strict-HIR tests | 2 passed |
| Perify tests | 50 passed; existing ownership oracle 340 cases (60 accept, 280 reject) |
| AST pipeline suite | 55 passed |
| AST Struct/native codegen suite | 20 passed |
| Strict-HIR suite | 46 passed |
| `cargo test --workspace` | Passed |
| `cargo fmt --all -- --check` | Passed |
| `cargo clippy --workspace --all-targets -- -D warnings` | Passed |

No dedicated mutation harness was added; this phase's requested validation did not require mutation testing.

## Remaining limits

Reference return is limited to direct parameter identity. It does not allow returning a field projection, a local owner borrow, an aggregate-stored reference, or a reference with branch-dependent origin. The compiler still has no public reference type syntax. Lifetime ends are scope-based and conservative. Foreign/FFI functions do not have a reference-return contract.
