# Perify HIR production readiness

Date: 2026-12-11. Overall **PARTIAL / NOT READY**. AST remains Perify decision authority; HIR remains shadow mode.

| Area | Status | Evidence / gap |
|---|---|---|
| HIR lowering/verifier | PARTIAL | Tested supported constructs and invariants pass; not exhaustive. |
| HIR CFG builder | PARTIAL | Root fallthrough cleanup fixed; arbitrary source CFG equivalence bounded. |
| Ownership/MaybeMoved | PARTIAL | Bounded exhaustive and source tests; common solver remains. |
| Loan/reborrow | PASS for documented local contract; PARTIAL overall | Direct/source matrices pass; escaping/dynamic references out of subset. |
| Place conflict | PARTIAL | AST/HIR CFG now preserve typed nested field read/write paths; field-level loans and partial moves remain unsupported. |
| Cleanup | PARTIAL | Joint ownership/loan path oracle; loops bounded/pruned. |
| Diagnostics/differential | PARTIAL | Code/location checked; common diagnostic and solver implementation. |
| LLVM backend | PASS for tested host regressions | HIR generator avoids AST adapter in regression. |
| Native borrow | PASS | Explicit regressions passed. |
| Android AArch64 | PASS host smoke only | Running host is aarch64-linux-android; no cross build. |
| Public API | PARTIAL | Workspace passes; no downstream compatibility suite. |
| Reproducibility | PARTIAL | Toolchain and commands recorded; Git/clean checkout unavailable. |
| Production decision path | BLOCKED for promotion | `compile()` still decides using AST and evaluates HIR as shadow. |

Quality gates: workspace 106 pass, fmt/clippy pass, native borrow and Android host smoke pass. Blocking evidence gaps include shared solver, finite oracle/differential, source projection scope, and clean-checkout provenance.

---

## Mega milestone update — 2026-12-11

# Perify HIR production readiness

Keputusan: **NOT READY / PARTIAL**.

| Area | Status | Bukti dan batas |
|---|---|---|
| HIR lowering | PARTIAL | 45/45 unit struktur AST/HIR dipetakan; tes lowering agregat, bukan satu tes per fitur. |
| Perify ownership/loan | PARTIAL | 1.309 oracle evidence records; bounded, shared solver contract/primitives. Bug borrow-after-move diperbaiki. |
| Cleanup | PARTIAL | 8 CFG plus pemetaan 16 kategori; belum lengkap atas seluruh control-flow/path tak terbatas. |
| Place conflict | PARTIAL | AST/HIR CFG retain field-index projections on rooted reads/writes; loan creation still supports direct bindings only. |
| Reborrow | PARTIAL | kontrak lokal teruji pada matriks; tidak menggeneralisasi semua lifetime bahasa. |
| AST/HIR differential | PARTIAL | 997 manifest rows; 0 mismatch/false accept/false reject pada corpus terdaftar. |
| Strict HIR | PARTIAL | compile cfg strict menjalankan HIR verifier/Perify, direct HIR constant fold dan LLVM; AST-specific checker, Perify builder, dan shadow comparator di-cfg out. Compatibility AST code tetap dikompilasi. |
| Optimizer/API | PARTIAL | strict route memakai HIR constant folding; default compatibility verify/optimizer masih memakai HIR→AST adapter. HIR API belum default production. |
| Production route | BLOCKED untuk promosi | default `compile()` masih memakai AST semantic checker dan AST Perify sebagai keputusan. |

AST tetap penentu produksi default; HIR tidak dipromosikan.

## Implementation checkpoint — 2026-12-13

HIR Perify now receives the same fixed-point, per-output-field reference-origin summaries that the HIR verifier computes. Calls returning reference-bearing Structs map each result field path to only the concrete argument loan(s) for its summarized parameter/path origins. Nested paths and branch-joined origins are retained; missing summary/loan mappings fail with `VUE-REF-022`. Parameter reference inputs are modeled as external loans at their individual paths in both AST and HIR CFGs, preserving origin identity and shadow trace parity.

Regression evidence for this patch: Strict-HIR production integration 79/79 passed, including native nested two-parameter field reborrow and rejection of a duplicate exclusive actual loan (`VUE-REF-016`). Default pipeline integration 64/64 passed. `cargo check --workspace` and `cargo fmt --all -- --check` passed. Full workspace tests were not run at this checkpoint. HIR remains opt-in; no promotion decision changed.

## Implementation checkpoint — 2026-12-13 (call-result field projection)

The HIR verifier's call alias check now resolves reference arguments through the fixed-point call-origin summary at their exact field path. This avoids comparing a call result's signature-template region against a sibling field's region while retaining `VUE-REF-016` when two paths resolve to the same concrete argument loan. Perify continues to check the concrete CFG loans independently.

Regression evidence: `strict_hir_reference_field_projection_from_call_keeps_loan_paths` checks native execution for distinct projected result fields and rejection when the same result field is supplied twice. Strict-HIR production tests pass 80/80; `cargo test --workspace` passes; `cargo check --workspace` and `cargo fmt --all -- --check` pass. A fresh Android AArch64 Stage 1→2→3 bootstrap passes using new output paths; Stage 2/3 IR are each 18,439 lines and byte-identical with SHA-256 `bf723804407134bb3a0ed1e253dd7ea80680db8c84ed96c1c53127043de413b1`. Stage 3 native smoke output is `120`, `30`, `Self-hosted Unicorn OK!`, `1`, exit 0.

This confirms bootstrap reproducibility for this compiler snapshot only. The Rust CLI and production compile route remain Rust-based; full self-hosting is still incomplete and HIR remains opt-in.
