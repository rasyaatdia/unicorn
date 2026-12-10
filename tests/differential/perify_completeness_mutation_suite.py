#!/usr/bin/env python3
"""Targeted cleanup/oracle/projection mutations in disposable workspace copies."""
from pathlib import Path
import shutil
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[2]
OUT = ROOT / "tests/differential/PERIFY-COMPLETENESS-MUTATIONS-2026-12-11-FINAL-RERUN-2.toml"
AST = "crates/vie-compiler/src/perify.rs"
HIR = "crates/vie-compiler/src/perify/hir.rs"
ORACLE = "crates/vie-compiler/src/perify/loan_oracle.rs"
MUTANTS = [
    ("PCM-001", AST,
     "if self.kini.is_some() {\n            self.emit_scope_ends(0);\n            self.terminate(Terminator::Goto {",
     "if self.kini.is_some() {\n            self.terminate(Terminator::Goto {",
     "AST normal fallthrough must clean root-scope loans",
     "normal_function_exit_cleans_root_scope_in_ast_and_hir_cfgs"),
    ("PCM-002", HIR,
     "if self.current.is_some() {\n            self.emit_scope_ends(0);\n            self.terminate(Terminator::Goto {",
     "if self.current.is_some() {\n            self.terminate(Terminator::Goto {",
     "HIR normal fallthrough must clean root-scope loans",
     "normal_function_exit_cleans_root_scope_in_ast_and_hir_cfgs"),
    ("PCM-003", AST,
     "exit_state.maybe_active.iter().min()",
     "exit_state.maybe_active.iter().filter(|_| false).min()",
     "CFG exit invariant must reject active loan leaks",
     "normal_function_exit_cleans_root_scope_in_ast_and_hir_cfgs"),
    ("PCM-004", ORACLE,
     "result.insert(id, if states.len() == 1 { *first } else { 2 });",
     "result.insert(id, *first);",
     "independent ownership path projection must retain MaybeMoved",
     "independent_cleanup_ownership_and_loan_path_oracle_checks_every_node"),
    ("PCM-005", ORACLE,
     "let parent_exclusive = matches!(parent, Some(0));",
     "let parent_exclusive = false;",
     "cleanup oracle must derive parent suspension from active child relation",
     "independent_cleanup_ownership_and_loan_path_oracle_checks_every_node"),
    ("PCM-006", ORACLE,
     "| (RefProjection::Tuple(_), RefProjection::Field(_)) => {\n                return RefOverlap::Uncertain;\n            }",
     "| (RefProjection::Tuple(_), RefProjection::Field(_)) => {\n                return RefOverlap::Contains;\n            }",
     "nested projection oracle must retain uncertain field/tuple overlap",
     "independent_nested_projection_overlap_exhaustive_depth_three"),
    ("PCM-007", ORACLE,
     "let expected_cleanup_valid = expected.terminal_loan_paths.iter().all(BTreeSet::is_empty);",
     "let expected_cleanup_valid = true;",
     "oracle must classify terminal loan leak as invalid cleanup",
     "independent_cleanup_ownership_and_loan_path_oracle_checks_every_node"),
    ("PCM-008", AST,
     "Some(status) => errors.push(diagnostic_for_status(\n                            cfg,\n                            loan.owner,\n                            status,\n                            instruction.span,\n                        )),",
     "Some(_status) => {},",
     "borrowing a moved owner must retain the use-after-move diagnostic",
     "borrowing_an_owner_after_move_is_rejected_in_ast_and_hir"),
]


def quote(value):
    return '"' + str(value).replace('\\', '\\\\').replace('"', '\\"').replace('\n', '\\n') + '"'


def save(rows):
    lines = ['version = 1', 'date = "2026-12-11"', f'total = {len(MUTANTS)}', f'completed = {len(rows)}', '']
    for row in rows:
        lines += ['', '[[mutant]]']
        for key in ("id", "source", "rule", "test", "command", "category", "assertion_failure", "output_tail"):
            lines.append(f'{key} = {quote(row[key])}')
        lines.append(f'exit_status = {row["exit_status"]}')
    lines += ['', '[summary]']
    for category in ("KILLED", "SURVIVED", "INVALID", "EQUIVALENT", "HARNESS_ERROR"):
        lines.append(f'{category.lower()} = {sum(r["category"] == category for r in rows)}')
    OUT.write_text('\n'.join(lines) + '\n')


def main():
    rows = []
    with tempfile.TemporaryDirectory(prefix="perify-complete-mut-", dir=ROOT) as tmp:
        work = Path(tmp) / "workspace"
        shutil.copytree(ROOT, work, ignore=shutil.ignore_patterns("target", ".git", "__pycache__", "perify-complete-mut-*"))
        for mid, relative, old, new, rule, test in MUTANTS:
            path = work / relative
            original = path.read_text()
            hits = original.count(old)
            command = (["cargo", "test", "-p", "vie-compiler", "--test", "pipeline", test] if mid == "PCM-008" else ["cargo", "test", "-p", "vie-compiler", "--lib", test])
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
                        position = next(i for i, line in enumerate(lines) if "panicked at" in line)
                        assertion = " | ".join(line.strip() for line in lines[position:position+5])
                    else:
                        category, assertion = "HARNESS_ERROR", "unclassified Cargo termination"
                    tail = '\n'.join(output.splitlines()[-18:])[-2400:]
                except subprocess.TimeoutExpired as error:
                    category, status, assertion = "HARNESS_ERROR", -1, f"timeout after {error.timeout}s"
                    tail = ""
                finally:
                    path.write_text(original)
            row = dict(id=mid, source=relative, rule=rule, test=test, command=' '.join(command),
                       category=category, exit_status=status, assertion_failure=assertion, output_tail=tail)
            rows.append(row)
            save(rows)
            print(f"{mid} {category} exit={status}", flush=True)
    save(rows)


if __name__ == "__main__":
    main()
