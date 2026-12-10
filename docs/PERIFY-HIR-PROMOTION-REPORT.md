# Perify HIR promotion decision

Date: 2026-12-11. **NOT PROMOTED.** AST remains production authority; HIR remains shadow mode.

Gates are conjunctive. Workspace tests (106), fmt, clippy, native borrow regressions, targeted oracle/differential and 7/7 new mutations pass. Native Android AArch64 host smoke prints `Halo dari Unicorn` and `16`. Promotion is blocked because (1) AST/HIR share solver and diagnostics; (2) oracle and cleanup path enumeration are bounded and share contract premises; (3) nested projections are internal-only, not source grammar features; (4) corpus does not prove all supported programs and zero false accept/reject applies only to tested cases; (5) external API compatibility and clean-checkout reproducibility unavailable because Git metadata is absent; (6) Android test is host smoke, not cross-target build.

Root fallthrough cleanup was fixed in AST and HIR CFG builders and exit invariant tested. Oracle Field/Tuple expectation was corrected. No production AST decision, grammar, LLVM backend or language semantics changed. Workspace quality gates PASS; cleanup/place/oracle/differential PARTIAL; production readiness PARTIAL. Next: supported-source inventory, solver-diverse differential, broader source CFG proof, clean exported-tree reproduction and target-specific Android evidence.

---

## Mega milestone update — 2026-12-11

# HIR promotion report — 2026-12-11

**Keputusan: NOT PROMOTED.**

Bukti lulus yang relevan: default workspace test 112/112, fmt check dan clippy workspace pass, strict-HIR compile check pass, satu strict-HIR parse→HIR verify/Perify→LLVM→native test pass, 340 bounded combined oracle cases pass, dan delapan cleanup mutations terbaru terbunuh.

Gate promosi belum tertutup: (1) default production `compile()` masih melakukan semantic checks dan Perify AST; strict-HIR opt-in bukan jalur default; (2) AST-specific checker/Perify builder/comparator telah di-cfg out dari strict; frontend AST, shared solver, dan compatibility AST codegen tetap dikompilasi sehingga binary isolation total belum terbukti; (3) strict mode menjalankan HIR constant fold langsung, sementara verifier/optimizer compatibility default masih memakai adapter HIR→AST; (4) oracle berbagi kontrak/primitif solver dan enumerasinya bounded; (5) seluruh 45 mutant terbaru terbunuh, tetapi kelas mutant tetap subset dari perilaku bahasa; (6) source nested projection belum ada; (7) Android AArch64 smoke tersedia pada host Termux, bukan bukti cross-target Android dari Linux/x86 host.

Tidak ada perubahan keputusan AST produksi. Promosi harus menunggu pemisahan optimizer/verifier/AST reference dan pengulangan semua gate pada tree final.
