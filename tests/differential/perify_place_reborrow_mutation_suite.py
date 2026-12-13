#!/usr/bin/env python3
"""Place/reborrow mutants in disposable workspaces; writes a new dated report."""
from pathlib import Path
import shutil
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[2]
OUT = ROOT / "tests/differential/PERIFY-PLACE-REBORROW-MUTATIONS-2026-12-11-FINAL-RERUN-2.toml"
TEST = "independent_place_and_reborrow_contract_matrix"
CLEANUP_TEST = "independent_cleanup_ownership_and_loan_path_oracle_checks_every_node"
PLACE = "crates/vie-compiler/src/perify/place.rs"
LOAN = "crates/vie-compiler/src/perify/loan.rs"
MUTANTS = [
    ("PRM-001", PLACE, "if left.binding != right.binding {", "if false {", "owner/root identity overlap filter"),
    ("PRM-002", PLACE, "(Projection::TupleIndex(x), Projection::TupleIndex(y)) if x != y =>", "(Projection::TupleIndex(x), Projection::TupleIndex(y)) if x == y =>", "tuple-place disjoint filtering"),
    ("PRM-003", PLACE, "if layout.fields_disjoint(&parent, *x, *y) =>", "if true =>", "unproved field disjointness", "nested_field_layout_proofs_are_scoped_to_their_parent_place"),
    ("PRM-004", LOAN, "if existing.kind == BorrowKind::Exclusive || loan.kind == BorrowKind::Exclusive {", "if existing.kind == BorrowKind::Exclusive && loan.kind == BorrowKind::Exclusive {", "shared/exclusive borrow conflict"),
    ("PRM-005", LOAN, "parent.state == LoanState::Ended || parent.borrower != loan.owner", "parent.state == LoanState::Ended || parent.borrower == loan.owner", "parent-child borrower relation"),
    ("PRM-006", LOAN, "self.loans[parent_id.0].state = LoanState::Suspended;", "self.loans[parent_id.0].state = LoanState::Active;", "parent suspension on child creation"),
    ("PRM-007", LOAN, "self.loans[parent_id.0].state = LoanState::Active;", "self.loans[parent_id.0].state = LoanState::Suspended;", "parent recovery after final child termination"),
    ("PRM-008", LOAN, "parent.kind == BorrowKind::Shared && loan.kind == BorrowKind::Exclusive", "false", "invalid shared-to-exclusive reborrow"),
    ("PRM-009", LOAN, "child.parent == Some(id) && child.state != LoanState::Ended", "false", "parent end before child cleanup"),
    ("PRM-010", "crates/vie-compiler/src/perify.rs", "if !state.bindings.contains_key(&id) {", "if false {", "ownership transfer for undeclared bindings", "independent_ownership_oracle_checks_fixed_point_states"),
    ("PRM-011", "crates/vie-compiler/src/llvm_hir.rs", "i32 0, i32 {index}\\n", "i32 0, i32 0\\n", "native HIR GEP field offset", "strict_hir_native_nested_nonzero_field_projection_aliases_correct_location", "strict-test"),
    ("PRM-012", "crates/vie-compiler/src/lib.rs", "i32 0, i32 {index}\\n", "i32 0, i32 0\\n", "native AST GEP field offset", "native_nested_nonzero_field_projection_aliases_correct_location", "ast-test"),
    ("PRM-013", "crates/vie-compiler/src/perify.rs", "joined\n            .maybe_active\n            .extend(state.maybe_active.iter().copied());", "joined\n            .maybe_active\n            .extend(std::iter::empty::<LoanId>());", "may-active field loan branch join", "ast_hir_field_loan_cfg_parity_matrix", "ast-test"),
    ("PRM-014", "crates/vie-compiler/src/perify.rs", "state.maybe_active.remove(&id);", "state.maybe_active.remove(&LoanId(usize::MAX));", "loop loan ending propagation", "ast_hir_field_loan_cfg_parity_matrix", "ast-test"),
]


def quote(s):
    return '"' + str(s).replace('\\', '\\\\').replace('"', '\\"').replace('\n', '\\n') + '"'


def save(rows):
    lines = ['version = 1', 'date = "2026-12-11"', f'total = {len(MUTANTS)}', f'completed = {len(rows)}', '']
    for row in rows:
        lines += ['', '[[mutant]]']
        for key in ("id", "source", "rule", "test", "command", "category", "assertion_failure", "output_tail"):
            lines.append(f'{key} = {quote(row[key])}')
        lines.append(f'exit_status = {row["exit_status"]}')
    lines += ['', '[summary]']
    for cat in ("KILLED", "SURVIVED", "INVALID", "EQUIVALENT", "HARNESS_ERROR"):
        lines.append(f'{cat.lower()} = {sum(row["category"] == cat for row in rows)}')
    OUT.write_text('\n'.join(lines) + '\n')


def main():
    rows = []
    with tempfile.TemporaryDirectory(prefix="perify-place-mut-", dir=ROOT) as td:
        work = Path(td) / "workspace"
        shutil.copytree(ROOT, work, ignore=shutil.ignore_patterns("target", ".git", "__pycache__", "perify-place-mut-*"))
        for item in MUTANTS:
            mid, relative, old, new, rule = item[:5]
            test = item[5] if len(item) > 5 else TEST
            mode = item[6] if len(item) > 6 else "lib"
            path = work / relative
            baseline = path.read_text()
            hits = baseline.count(old)
            if mode == "strict-test":
                command = ["cargo", "test", "-p", "vie-compiler", "--no-default-features", "--features", "strict-hir", "--test", "hir_production_no_ast", test]
            elif mode == "ast-test":
                command = ["cargo", "test", "-p", "vie-compiler", "--test", "ast_struct_codegen", test]
            else:
                command = ["cargo", "test", "-p", "vie-compiler", "--lib", test]
            if hits != 1:
                status, code, assertion, tail = "INVALID", -1, f"mutation anchor count={hits}; expected 1", ""
            else:
                path.write_text(baseline.replace(old, new, 1))
                run = subprocess.run(command, cwd=work, text=True, stdout=subprocess.PIPE,
                                     stderr=subprocess.STDOUT, timeout=300)
                output = run.stdout
                code = run.returncode
                if "could not compile" in output or "error[E" in output:
                    status, assertion = "INVALID", "mutant did not compile"
                elif "running 1 test" not in output or "test result:" not in output:
                    status, assertion = "HARNESS_ERROR", "target test did not run exactly once"
                elif code == 0 and "test result: ok. 1 passed" in output:
                    status, assertion = "SURVIVED", "target test passed under mutation"
                elif code != 0 and "test result: FAILED" in output and "panicked at" in output:
                    status = "KILLED"
                    lines = output.splitlines()
                    pi = next(i for i, line in enumerate(lines) if "panicked at" in line)
                    assertion = " | ".join(line.strip() for line in lines[pi:pi+5])
                else:
                    status, assertion = "HARNESS_ERROR", "unclassified Cargo termination"
                tail = '\n'.join(output.splitlines()[-18:])[-2400:]
                path.write_text(baseline)
            row = dict(id=mid,source=relative,rule=rule,test=test,command=' '.join(command),
                       category=status,exit_status=code,assertion_failure=assertion,output_tail=tail)
            rows.append(row)
            save(rows)
            print(f"{mid} {status} exit={code}", flush=True)
    save(rows)


if __name__ == "__main__":
    main()
