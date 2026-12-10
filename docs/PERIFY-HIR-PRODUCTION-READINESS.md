# Perify HIR production readiness

Date: 2026-12-11. Overall **PARTIAL / NOT READY**. AST remains Perify decision authority; HIR remains shadow mode.

| Area | Status | Evidence / gap |
|---|---|---|
| HIR lowering/verifier | PARTIAL | Tested supported constructs and invariants pass; not exhaustive. |
| HIR CFG builder | PARTIAL | Root fallthrough cleanup fixed; arbitrary source CFG equivalence bounded. |
| Ownership/MaybeMoved | PARTIAL | Bounded exhaustive and source tests; common solver remains. |
| Loan/reborrow | PASS for documented local contract; PARTIAL overall | Direct/source matrices pass; escaping/dynamic references out of subset. |
| Place conflict | PARTIAL | Internal projections pass; source place is direct-binding only. |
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
| Place conflict | PARTIAL | internal projection matrix; grammar hanya direct binding untuk borrow. |
| Reborrow | PARTIAL | kontrak lokal teruji pada matriks; tidak menggeneralisasi semua lifetime bahasa. |
| AST/HIR differential | PARTIAL | 997 manifest rows; 0 mismatch/false accept/false reject pada corpus terdaftar. |
| Strict HIR | PARTIAL | compile cfg strict menjalankan HIR verifier/Perify, direct HIR constant fold dan LLVM; AST-specific checker, Perify builder, dan shadow comparator di-cfg out. Compatibility AST code tetap dikompilasi. |
| Optimizer/API | PARTIAL | strict route memakai HIR constant folding; default compatibility verify/optimizer masih memakai HIR→AST adapter. HIR API belum default production. |
| Production route | BLOCKED untuk promosi | default `compile()` masih memakai AST semantic checker dan AST Perify sebagai keputusan. |

AST tetap penentu produksi default; HIR tidak dipromosikan.
