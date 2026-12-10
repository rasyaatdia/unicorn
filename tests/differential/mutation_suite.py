#!/usr/bin/env python3
"""Run manual source mutants in an ephemeral workspace copy; never edits this tree."""
from pathlib import Path
import shutil
import subprocess
import tempfile
import tomllib

ROOT = Path(__file__).resolve().parents[2]
OUT = ROOT / "tests/differential/MUTATION_RESULTS.toml"
PERIFY = "crates/vie-compiler/src/perify.rs"
LOAN = "crates/vie-compiler/src/perify/loan.rs"
PIPE = "p24_reborrow_parent_state_and_borrowing_matrix"
CLEAN = "p24_scope_and_control_flow_cleanup_matrix"
REGISTRY = "suspended_ended_and_moved_through_borrowers_are_rejected"
SIBLING = "shared_sibling_reborrows_keep_parent_suspended_until_all_children_end"

# Each entry alters exactly one semantic rule in a disposable source copy.
MUTANTS = [
("MUT-001", PERIFY, "if !definite.contains(&parent_id) || parent_suspended", "if parent_suspended", PIPE, "Ended-parent reborrow validation"),
("MUT-002", PERIFY, "if !definite.contains(&parent_id) || parent_suspended", "if !active.contains(&parent_id) || parent_suspended", PIPE, "Definitely-active parent validation at branch merge"),
("MUT-003", PERIFY, "if loan.kind == BorrowKind::Exclusive || prior.kind == BorrowKind::Exclusive", "if loan.kind == BorrowKind::Exclusive && prior.kind == BorrowKind::Exclusive", PIPE, "Shared/exclusive creation conflict"),
("MUT-004", PERIFY, "if loan.kind == BorrowKind::Exclusive || prior.kind == BorrowKind::Exclusive", "if false", PIPE, "Exclusive creation conflict"),
("MUT-005", PERIFY, "is_loan_ancestor(cfg, *active_id, loan)", "false", PIPE, "Nested exclusive reborrow ancestor exemption"),
("MUT-006", PERIFY, "loan.kind == BorrowKind::Exclusive\n                                    || child.kind == BorrowKind::Exclusive", "loan.kind == BorrowKind::Exclusive\n                                    || child.kind == BorrowKind::Shared", PIPE, "Shared sibling reborrow exemption"),
("MUT-007", PERIFY, "loan.kind == BorrowKind::Exclusive\n                                    || child_loan.kind == BorrowKind::Exclusive", "loan.kind == BorrowKind::Exclusive\n                                    && child_loan.kind == BorrowKind::Exclusive", PIPE, "Parent suspension during shared child"),
("MUT-008", PERIFY, "active.remove(&id);\n                    definite.remove(&id);", "active.clear();\n                    definite.remove(&id);", PIPE, "EndLoan must preserve unrelated loans"),
("MUT-009", PERIFY, "if !definite.contains(&id) {", "if false {", "loan_conflicts_are_rejected_by_cfg_dataflow", "Borrower definitely-active availability"),
("MUT-010", PERIFY, "InstructionKind::WritePlace(_) | InstructionKind::MovePlace(_) => {\n                                    true\n                                }", "InstructionKind::WritePlace(_) => false,\n                                InstructionKind::MovePlace(_) => true,", PIPE, "Owner write permission"),
("MUT-011", PERIFY, "InstructionKind::WritePlace(_) | InstructionKind::MovePlace(_) => {\n                                    true\n                                }", "InstructionKind::WritePlace(_) => true,\n                                InstructionKind::MovePlace(_) => false,", PIPE, "Owner move permission"),
("MUT-012", LOAN, "parent.state == LoanState::Ended || parent.borrower != loan.owner", "parent.borrower != loan.owner", "ended_parent_cannot_be_reborrowed", "Ended parent validation in registry API"),
("MUT-013", LOAN, "LoanState::Suspended => return Err(\"loan sedang ditangguhkan child\".into()),", "LoanState::Suspended => {},", REGISTRY, "Parent suspension access guard"),
("MUT-014", PERIFY, "self.emit_scope_ends(depth);", "// mutant: omitted lexical cleanup", CLEAN, "Scope cleanup emission"),
("MUT-015", PERIFY, ".maybe_active\n            .extend(state.maybe_active.iter().copied());", ".maybe_active\n            .retain(|loan| state.maybe_active.contains(loan));", "bounded_cfgs_match_independent_whole_graph_oracle", "May-active branch merge"),
("MUT-016", PERIFY, "if reachable.contains(succ) && !queued[succ.0] {", "if false && reachable.contains(succ) && !queued[succ.0] {", "bounded_cfgs_match_independent_whole_graph_oracle", "Loop back-edge worklist propagation"),
("MUT-017", PERIFY, "InstructionKind::ReadPlace(_) => loan.kind == BorrowKind::Exclusive,", "InstructionKind::ReadPlace(_) => false,", PIPE, "Owner read under exclusive loan"),
("MUT-018", LOAN, "let allowed_via = match access {\n                Access::Read => true,\n                Access::Write => loan.kind == BorrowKind::Exclusive,\n                Access::Move => false,", "let allowed_via = match access {\n                Access::Read => true,\n                Access::Write => loan.kind == BorrowKind::Exclusive,\n                Access::Move => true,", "exclusive_denies_owner_access_but_allows_borrower_read_and_write", "Borrower move permission"),
]


def write_toml(results):
    lines = ['mutation_version = 1', f'total = {len(results)}', '']
    for r in results:
        lines += ['[[mutation]]', f'id = "{r["id"]}"', f'file = "{r["file"]}"',
                  f'rule = "{r["rule"]}"', f'test = "{r["test"]}"',
                  f'status = "{r["status"]}"', f'command = "{r["command"]}"',
                  f'evidence = "{r["evidence"]}"', '']
    killed = sum(r['status'] == 'KILLED' for r in results)
    denominator = sum(r['status'] in {'KILLED', 'SURVIVED'} for r in results)
    lines += ['[summary]', f'killed = {killed}', f'denominator = {denominator}',
              f'score = "{killed}/{denominator}"',
              f'survived = {sum(r["status"] == "SURVIVED" for r in results)}',
              f'invalid = {sum(r["status"] == "INVALID" for r in results)}',
              f'equivalent = {sum(r["status"] == "EQUIVALENT" for r in results)}']
    OUT.write_text('\n'.join(lines) + '\n')


def main():
    results = []
    with tempfile.TemporaryDirectory(prefix="unicorn-p25-mutation-", dir=ROOT) as td:
        copy = Path(td) / "workspace"
        shutil.copytree(ROOT, copy, ignore=shutil.ignore_patterns("target", ".git", "unicorn-p25-mutation-*"))
        for mid, rel, old, new, test, rule in MUTANTS:
            path = copy / rel
            baseline = path.read_text()
            count = baseline.count(old)
            command = f"cargo test -p vie-compiler --lib {test}" if test.startswith("bounded_") else (
                f"cargo test -p vie-compiler --test pipeline {test}" if test.startswith(("p24_", "loan_conflicts_")) else
                f"cargo test -p vie-compiler --lib {test}")
            if count != 1:
                result = dict(id=mid, file=rel, rule=rule, test=test, status="INVALID", command=command,
                              evidence=f"expected one mutation anchor, found {count}")
            else:
                path.write_text(baseline.replace(old, new, 1))
                run = subprocess.run(command, cwd=copy, shell=True, text=True, stdout=subprocess.PIPE,
                                     stderr=subprocess.STDOUT, timeout=240)
                status = "INVALID" if "0 tests" in run.stdout or "could not compile" in run.stdout else ("KILLED" if run.returncode != 0 else "SURVIVED")
                tail = run.stdout[-700:].replace('"', "'").replace('\n', ' | ')
                result = dict(id=mid, file=rel, rule=rule, test=test, status=status, command=command,
                              evidence=f"exit={run.returncode}; {tail}")
                path.write_text(baseline)
            results.append(result)
            write_toml(results)
            print(f"{mid} {result['status']} :: {result['rule']}", flush=True)
    write_toml(results)
    print(f"results: {OUT}")

if __name__ == "__main__":
    main()
