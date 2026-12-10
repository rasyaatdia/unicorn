#!/usr/bin/env python3
"""Mutation checks for HIR Perify and shared solver; changes only a disposable copy."""
from pathlib import Path
import shutil
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[2]
OUT = ROOT / "tests/differential/HIR_MUTATION_RESULTS.toml"
HIR_PERIFY = "crates/vie-compiler/src/perify/hir.rs"
HIR_LOWER = "crates/vie-compiler/src/hir.rs"
PERIFY = "crates/vie-compiler/src/perify.rs"
PIPELINE = "perify_hir_shadow_matches_ast_oracle_for_loan_and_cfg_matrix"
EXPANDED = "hir_shadow_expanded_control_flow_and_cleanup_matrix"
OWNER_ORACLE = "independent_ownership_oracle_checks_fixed_point_states"
LOAN_ORACLE = "bounded_cfgs_match_independent_whole_graph_oracle"

MUTANTS = [
    ("HPM-001", HIR_PERIFY, "self.append(event, value.span);", "let _ = event;", PIPELINE, "loan event generation"),
    ("HPM-002", HIR_PERIFY, "scope.get(&id).copied()", "scope.get(&id.wrapping_add(1)).copied()", PIPELINE, "BindingId mapping"),
    ("HPM-003", HIR_PERIFY, "LoanId(raw_loan_id as usize)", "LoanId(raw_loan_id as usize + 1)", PIPELINE, "HirLoanId mapping"),
    ("HPM-004", HIR_PERIFY, "let parent = self.borrower_loans.get(&owner).copied();", "let parent: Option<LoanId> = None;", EXPANDED, "reborrow parent relation"),
    ("HPM-005", HIR_PERIFY, "self.append(InstructionKind::EndLoan { id, explicit: true }, stmt.span);", "let _ = id;", PIPELINE, "EndBorrow handling"),
    ("HPM-006", HIR_PERIFY, "if nested && self.current.is_some() {\n            self.emit_scope_ends(depth);\n        }", "if nested && self.current.is_some() { /* mutant cleanup omission */ }", EXPANDED, "normal scope cleanup"),
    ("HPM-007", HIR_PERIFY, "target: ctx.header,\n                    span: Some(stmt.span),", "target: ctx.keluar,\n                    span: Some(stmt.span),", EXPANDED, "continue CFG edge"),
    ("HPM-008", HIR_PERIFY, "self.new_block(Some(JoinKind::Branch))", "self.new_block(Some(JoinKind::General))", EXPANDED, "branch merge classification"),
    ("HPM-009", HIR_PERIFY, "self.emit_scope_ends(0);", "// mutant omitted return cleanup", EXPANDED, "return scope cleanup"),
    ("HPM-010", HIR_PERIFY, "then_block,\n                    else_block,\n                    span: stmt.span,", "then_block: else_block,\n                    else_block: then_block,\n                    span: stmt.span,", EXPANDED, "branch CFG edge"),
    ("HPM-011", PERIFY, "if reachable.contains(succ) && !queued[succ.0] {\n                pending.push_back(*succ);", "if false && reachable.contains(succ) && !queued[succ.0] {\n                pending.push_back(*succ);", LOAN_ORACLE, "loop fixed-point requeue"),
    ("HPM-012", PERIFY, ".maybe_active\n            .extend(state.maybe_active.iter().copied());", ".maybe_active\n            .retain(|loan| state.maybe_active.contains(loan));", LOAN_ORACLE, "may-active join"),
    ("HPM-013", PERIFY, ".definitely_active\n            .retain(|loan| state.definitely_active.contains(loan));", ".definitely_active\n            .extend(state.definitely_active.iter().copied());", LOAN_ORACLE, "definitely-active join"),
    ("HPM-014", PERIFY, "if matches!(state.get(&id), Some(StatusPindah::Hidup)) {\n                    state.insert(id, StatusPindah::Dipindah(instruction.span));\n                }", "if false {\n                    state.insert(id, StatusPindah::Dipindah(instruction.span));\n                }", OWNER_ORACLE, "move ownership transfer"),
    ("HPM-015", HIR_LOWER, ".then(|| ids.loan())", ".then_some(ids.loan())", "hir_lowering_assigns_explicit_loan_ids_to_borrower_bindings", "loan identity assignment at lowering"),
]

def quote(value):
    return '"' + value.replace('\\', '\\\\').replace('"', '\\"').replace('\n', '\\n') + '"'

def write_results(results):
    lines = ["version = 1", f"total = {len(results)}", ""]
    for item in results:
        lines += ["[[mutant]]", f"id = {quote(item['id'])}", f"file = {quote(item['file'])}",
                  f"rule = {quote(item['rule'])}", f"test = {quote(item['test'])}",
                  f"status = {quote(item['status'])}", f"evidence = {quote(item['evidence'])}", ""]
    lines.append("[summary]")
    for status in ("KILLED", "SURVIVED", "INVALID", "EQUIVALENT"):
        lines.append(f"{status.lower()} = {sum(x['status'] == status for x in results)}")
    lines.append(f"score_denominator = {sum(x['status'] in {'KILLED', 'SURVIVED'} for x in results)}")
    OUT.write_text('\n'.join(lines) + '\n')

def main():
    results = []
    with tempfile.TemporaryDirectory(prefix="hir-mutation-", dir=ROOT) as td:
        copy = Path(td) / "workspace"
        shutil.copytree(ROOT, copy, ignore=shutil.ignore_patterns("target", ".git", "hir-mutation-*"))
        for mid, rel, old, new, test, rule in MUTANTS:
            path = copy / rel
            base = path.read_text()
            count = base.count(old)
            if count != 1:
                row = dict(id=mid, file=rel, rule=rule, test=test, status="INVALID", evidence=f"mutation anchor count={count}")
            else:
                path.write_text(base.replace(old, new, 1))
                cmd = ["cargo", "test", "-p", "vie-compiler", "--test", "pipeline", test] if test in (PIPELINE, EXPANDED, "hir_lowering_assigns_explicit_loan_ids_to_borrower_bindings") else ["cargo", "test", "-p", "vie-compiler", "--lib", test]
                run = subprocess.run(cmd, cwd=copy, text=True, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, timeout=300)
                status = "INVALID" if "could not compile" in run.stdout or "0 tests" in run.stdout else ("KILLED" if run.returncode else "SURVIVED")
                row = dict(id=mid, file=rel, rule=rule, test=test, status=status, evidence=f"exit={run.returncode}; " + run.stdout[-450:].replace('\n', ' | '))
                path.write_text(base)
            results.append(row); write_results(results)
            print(f"{mid} {row['status']} {rule}", flush=True)
    write_results(results)

if __name__ == "__main__": main()
