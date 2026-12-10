#!/usr/bin/env python3
"""Targeted reborrow contract mutations; each mutant runs in a disposable workspace."""
from pathlib import Path
import shutil
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[2]
OUT = ROOT / "tests/differential/PERIFY-REBORROW-SEMANTICS-MUTATIONS-2026-12-11-FINAL-RERUN-2.toml"
LOAN = "crates/vie-compiler/src/perify/loan.rs"
HIR = "crates/vie-compiler/src/perify/hir.rs"
PIPELINE = "crates/vie-compiler/tests/pipeline.rs"
MUTANTS = [
    ("RSM-001", LOAN, "self.loans[parent_id.0].state = LoanState::Suspended;", "self.loans[parent_id.0].state = LoanState::Active;", "child creation must suspend exclusive parent", "--lib", "suspended_ended_and_moved_through_borrowers_are_rejected"),
    ("RSM-002", LOAN, "LoanState::Suspended => return Err(\"loan sedang ditangguhkan child\".into()),", "LoanState::Suspended => {},", "direct parent access must be rejected while suspended", "--lib", "suspended_ended_and_moved_through_borrowers_are_rejected"),
    ("RSM-003", LOAN, "via == Some(loan.id) || via_ancestors.contains(&loan.id)", "via == Some(loan.id)", "valid access through active child excludes suspended ancestors", "--lib", "suspended_ended_and_moved_through_borrowers_are_rejected"),
    ("RSM-004", LOAN, "parent.kind == BorrowKind::Shared && loan.kind == BorrowKind::Exclusive", "false", "shared parent must reject exclusive child", "--lib", "reborrow_kind_matrix_accepts_and_rejects_by_parent_kind"),
    ("RSM-005", LOAN, "child.parent == Some(id) && child.state != LoanState::Ended", "false", "active child prevents parent termination", "--lib", "parent_child_relationship_requires_correct_owner_and_cleanup_order"),
    ("RSM-006", LOAN, "self.loans[parent_id.0].state = LoanState::Active;", "self.loans[parent_id.0].state = LoanState::Suspended;", "parent recovers after final child ends", "--lib", "reborrow_kind_matrix_accepts_and_rejects_by_parent_kind"),
    ("RSM-007", HIR, "endings.sort_by_key(|(loan, _)| std::cmp::Reverse(loan.0));", "endings.sort_by_key(|(loan, _)| loan.0);", "nested scope cleanup must end child before parent", "--test", "hir_shadow_cleanup_ownership_multibinding_differential_matrix"),
    ("RSM-008", LOAN, "parent.state == LoanState::Ended || parent.borrower != loan.owner", "parent.state == LoanState::Ended || false", "child owner must match parent borrower", "--lib", "parent_child_relationship_requires_correct_owner_and_cleanup_order"),
    ("RSM-009", HIR, "for (loan, span) in endings {", "for (loan, span) in endings.into_iter().filter(|(loan, _)| loan.0 == 0) {", "scope cleanup must not omit child loans", "--test", "hir_shadow_cleanup_ownership_multibinding_differential_matrix"),
]


def q(value):
    return '"' + str(value).replace('\\', '\\\\').replace('"', '\\"').replace('\n', '\\n') + '"'


def save(rows):
    lines = ['version = 1', 'date = "2026-12-11"', f'total = {len(MUTANTS)}', f'completed = {len(rows)}', '']
    for row in rows:
        lines += ['', '[[mutant]]']
        for key in ("id", "source", "rule", "test", "command", "category", "assertion_failure", "output_tail"):
            lines.append(f'{key} = {q(row[key])}')
        lines.append(f'exit_status = {row["exit_status"]}')
    lines += ['', '[summary]']
    for cat in ("KILLED", "SURVIVED", "INVALID", "EQUIVALENT", "HARNESS_ERROR"):
        lines.append(f'{cat.lower()} = {sum(row["category"] == cat for row in rows)}')
    OUT.write_text('\n'.join(lines) + '\n')


def main():
    rows = []
    with tempfile.TemporaryDirectory(prefix="perify-reborrow-mut-", dir=ROOT) as tmp:
        work = Path(tmp) / "workspace"
        shutil.copytree(ROOT, work, ignore=shutil.ignore_patterns("target", ".git", "__pycache__", "perify-reborrow-mut-*"))
        for mid, rel, old, new, rule, mode, test in MUTANTS:
            path = work / rel
            original = path.read_text()
            hits = original.count(old)
            command = ["cargo", "test", "-p", "vie-compiler"]
            if mode == "--test":
                command += ["--test", "pipeline", test]
            else:
                command += [mode, test]
            if hits != 1:
                category, status, assertion, tail = "INVALID", -1, f"mutation anchor count={hits}; expected 1", ""
            else:
                path.write_text(original.replace(old, new, 1))
                try:
                    run = subprocess.run(command, cwd=work, text=True, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, timeout=300)
                    output, status = run.stdout, run.returncode
                    if "could not compile" in output or "error[E" in output:
                        category, assertion = "INVALID", "mutant did not compile"
                    elif "running 1 test" not in output or "test result:" not in output:
                        category, assertion = "HARNESS_ERROR", "target test did not run exactly once"
                    elif status == 0 and "test result: ok. 1 passed" in output:
                        category, assertion = "SURVIVED", "target test passed under mutation"
                    elif status != 0 and "test result: FAILED" in output and "panicked at" in output:
                        category = "KILLED"
                        lines = output.splitlines()
                        pos = next(i for i, line in enumerate(lines) if "panicked at" in line)
                        assertion = " | ".join(line.strip() for line in lines[pos:pos+5])
                    else:
                        category, assertion = "HARNESS_ERROR", "unclassified Cargo termination"
                    tail = '\n'.join(output.splitlines()[-18:])[-2400:]
                except subprocess.TimeoutExpired as exc:
                    category, status, assertion = "HARNESS_ERROR", -1, f"timeout after {exc.timeout}s"
                    tail = (exc.stdout or "")[-2400:] if isinstance(exc.stdout, str) else ""
                finally:
                    path.write_text(original)
            row = dict(id=mid, source=rel, rule=rule, test=test, command=' '.join(command), category=category,
                       exit_status=status, assertion_failure=assertion, output_tail=tail)
            rows.append(row)
            save(rows)
            print(f"{mid} {category} exit={status}", flush=True)
    save(rows)


if __name__ == "__main__":
    main()
