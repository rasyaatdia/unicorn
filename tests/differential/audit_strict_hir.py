#!/usr/bin/env python3
"""Static guard for the strict compile call path; this is not a whole-program proof."""
from pathlib import Path
import re

ROOT = Path(__file__).resolve().parents[2]
lib = (ROOT / "crates/vie-compiler/src/lib.rs").read_text()
perify = (ROOT / "crates/vie-compiler/src/perify.rs").read_text()
llvm = (ROOT / "crates/vie-compiler/src/llvm_hir.rs").read_text()
compiler_manifest = (ROOT / "crates/vie-compiler/Cargo.toml").read_text()
assert 'strict-hir = []' in compiler_manifest
strict_start = lib.index('#[cfg(feature = "strict-hir")]\npub fn compile(')
body_start = lib.index('{', strict_start)
depth = 0
end = None
for index in range(body_start, len(lib)):
    if lib[index] == '{':
        depth += 1
    elif lib[index] == '}':
        depth -= 1
        if depth == 0:
            end = index + 1
            break
assert end is not None
body = lib[body_start:end]
for forbidden in ("check_block(", "perify::analyze(", "hir::to_ast(", "verify_ir(", "optimize(", "llvm_ir_ast("):
    assert forbidden not in body, f"strict compile path references {forbidden}"
for required in ("hir::lower(", "hir::verify(", "perify::analyze_hir(", "fold_hir_block("):
    assert required in body, f"strict compile path lacks {required}"
assert "llvm_hir::generate(m)" in lib
assert "super::hir::verify(&ir.hir)" in llvm
assert 'cfg(not(feature = "strict-hir"))' in perify
assert 'cfg(not(feature = "strict-hir"))' in lib
assert (ROOT / "crates/vie-compiler/tests/hir_production_no_ast.rs").exists()
print("strict HIR source call-path audit PASS (AST-specific checker/Perify CFG builder excluded; shared solver and frontend remain)")
