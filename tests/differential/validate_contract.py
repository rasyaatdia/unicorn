#!/usr/bin/env python3
"""Fail closed when the declared P2 verification boundary drifts from AST/lowering."""
from pathlib import Path
import re
import tomllib

ROOT = Path(__file__).resolve().parents[2]
contract = tomllib.loads((ROOT / "VERIFICATION_CONTRACT.toml").read_text())
syntax = (ROOT / "crates/vie-syntax/src/lib.rs").read_text()
perify = (ROOT / "crates/vie-compiler/src/perify.rs").read_text()
pipeline = (ROOT / "crates/vie-compiler/tests/pipeline.rs").read_text()
oracle = (ROOT / "crates/vie-compiler/src/perify/loan_oracle.rs").read_text()
manifest = tomllib.loads((ROOT / "tests/differential/MANIFEST.toml").read_text())

def enum_body(name):
    match = re.search(rf"pub enum {name} \{{(.*?)\n\}}", syntax, re.S)
    assert match, f"cannot inspect AST enum {name}"
    return match.group(1)

expr, ty = enum_body("Expr"), enum_body("Type")
assumptions = contract["assumptions"]
assert assumptions["closure_capture"] == "NOT_SUPPORTED" and not re.search(r"\bClosure\b|\bLambda\b", expr)
assert assumptions["generic_lifetime"] == "NOT_SUPPORTED" and not re.search(r"\bLifetime\b|\bReference\b", ty)
assert "LoanId(self.cfg.loans.len())" in perify, "static LoanId creation changed; review contract"
assert "borrow harus disimpan ke binding langsung" in perify
assert "borrow hanya menerima binding langsung" in perify
assert "Stmt::Return" in perify and "self.lower_expr(value)?;" in perify
assert "Stmt::Assign" in perify and "self.lower_expr(value)?;" in perify
assert "projections: Vec::new()" in perify, "place lowering changed; review direct-place contract"
assert "fn emit_scope_ends" in perify and "self.emit_scope_ends(depth);" in perify
assert "self.emit_scope_ends(loop_context.scope_depth);" in perify
assert "self.emit_scope_ends(0);" in perify
assert "p24_scope_and_control_flow_cleanup_matrix" in pipeline
assert "bounded_cfgs_match_independent_whole_graph_oracle" in oracle
bounds = contract["verified_cfg_bounds"]
assert bounds["state_flow_comparisons"] == sum(c["kind"] == "loan_flow_cfg_state" for c in manifest["case"])
assert bounds["linear_semantic_sequences"] == sum(c["kind"] == "linear_borrow_semantics" for c in manifest["case"])
assert bounds["reborrow_scenarios"] == sum(c["kind"] == "reborrow_and_suspension" for c in manifest["case"])
assert bounds["pipeline_regressions"] == sum(c["kind"] in {"pipeline_borrow_regression", "pipeline_scope_cleanup"} for c in manifest["case"])
assert set(contract["sensitive_files"]["paths"]) >= {
    "crates/vie-syntax/src/lib.rs", "crates/vie-compiler/src/perify.rs",
    "crates/vie-compiler/src/perify/loan.rs", "tests/differential/MANIFEST.toml",
}
print("contract source checks PASS; no GitHub Actions workflow found, local enforcement only")
