#!/usr/bin/env python3
"""Mutasi terarah untuk oracle multi-binding Perify, hanya pada salinan sementara."""
from pathlib import Path
import shutil
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[2]
OUT = ROOT / "tests/differential/HIR_MULTI_BINDING_MUTATION_RESULTS.toml"
HIR = "crates/vie-compiler/src/perify/hir.rs"
PERIFY = "crates/vie-compiler/src/perify.rs"
PIPELINE_TEST = "hir_shadow_multi_owner_cleanup_and_binding_identity_matrix"
LOAN_TEST = "independent_multi_loan_may_must_oracle_covers_branch_loop_and_cleanup"
MUTANTS = [
    ("HMM-001", HIR, "let id = BindingId(self.cfg.bindings.len());", "let id = BindingId(0);", PIPELINE_TEST, "kolisi BindingId"),
    ("HMM-002", HIR, "let loan_id = LoanId(raw_loan_id as usize);", "let loan_id = LoanId(0);", PIPELINE_TEST, "kolisi LoanId"),
    ("HMM-003", HIR, "let parent = self.borrower_loans.get(&owner).copied();", "let parent: Option<LoanId> = None;", PIPELINE_TEST, "relasi induk-anak loan salah"),
    ("HMM-004", PERIFY, "state.maybe_active.remove(&id);", "state.maybe_active.clear();", LOAN_TEST, "cleanup satu loan mengakhiri semua loan"),
    ("HMM-005", HIR, "self.emit_scope_ends(depth);", "self.emit_scope_ends(0);", PIPELINE_TEST, "cleanup scope terlalu dini"),
    ("HMM-006", PERIFY, ".definitely_active\n            .retain(|loan| state.definitely_active.contains(loan));", ".definitely_active\n            .extend(state.definitely_active.iter().copied());", LOAN_TEST, "merge may/must keliru"),
    ("HMM-007", HIR, "self.emit_scope_ends(ctx.scope_depth);\n                self.terminate(Terminator::Goto {\n                    target: ctx.keluar,", "/* mutant melewatkan cleanup break */\n                self.terminate(Terminator::Goto {\n                    target: ctx.keluar,", PIPELINE_TEST, "cleanup break dihilangkan"),
    ("HMM-008", HIR, "let owner = self.resolve(owner_hir, owner_expr.span)?;", "let owner = BindingId(0);", PIPELINE_TEST, "owner beberapa binding tertukar"),
    ("HMM-009", HIR, "self.emit_scope_ends(ctx.scope_depth);\n                self.terminate(Terminator::Goto {\n                    target: ctx.header,", "/* mutant melewatkan cleanup continue */\n                self.terminate(Terminator::Goto {\n                    target: ctx.header,", PIPELINE_TEST, "cleanup continue dihilangkan"),
]

def q(s):
    return '"' + s.replace('\\', '\\\\').replace('"', '\\"').replace('\n', '\\n') + '"'

def write(rows):
    lines = ["version = 1", f"total = {len(MUTANTS)}", f"completed = {len(rows)}", ""]
    for r in rows:
        lines += ["[[mutant]]", f"id = {q(r['id'])}", f"file = {q(r['file'])}", f"rule = {q(r['rule'])}", f"test = {q(r['test'])}", f"status = {q(r['status'])}", f"evidence = {q(r['evidence'])}", ""]
    lines += ["[summary]"]
    for status in ("KILLED", "SURVIVED", "INVALID", "EQUIVALENT"):
        lines.append(f"{status.lower()} = {sum(r['status'] == status for r in rows)}")
    lines.append(f"score_denominator = {sum(r['status'] in {'KILLED', 'SURVIVED'} for r in rows)}")
    OUT.write_text("\n".join(lines) + "\n")

def main():
    rows = []
    with tempfile.TemporaryDirectory(prefix="hir-multi-mut-", dir=ROOT) as tmp:
        copy = Path(tmp) / "workspace"
        shutil.copytree(ROOT, copy, ignore=shutil.ignore_patterns("target", ".git", "hir-multi-mut-*"))
        for mid, rel, old, new, test, rule in MUTANTS:
            path = copy / rel
            original = path.read_text()
            count = original.count(old)
            if count != 1:
                row = dict(id=mid, file=rel, rule=rule, test=test, status="INVALID", evidence=f"anchor count={count}")
            else:
                path.write_text(original.replace(old, new, 1))
                cmd = (["cargo", "test", "-p", "vie-compiler", "--test", "pipeline", test]
                       if test == PIPELINE_TEST else ["cargo", "test", "-p", "vie-compiler", "--lib", test])
                run = subprocess.run(cmd, cwd=copy, text=True, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, timeout=300)
                invalid = "could not compile" in run.stdout or "running 0 tests" in run.stdout
                status = "INVALID" if invalid else ("KILLED" if run.returncode else "SURVIVED")
                row = dict(id=mid, file=rel, rule=rule, test=test, status=status, evidence=f"exit={run.returncode}; " + run.stdout[-350:].replace("\n", " | "))
                path.write_text(original)
            rows.append(row)
            write(rows)
            print(f"{mid} {row['status']} {rule}", flush=True)
    write(rows)

if __name__ == "__main__":
    main()
