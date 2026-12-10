#!/usr/bin/env python3
"""Re-run and classify HMM mutants without changing the historical result file."""
from pathlib import Path
import shutil
import subprocess
import tempfile

from hir_multi_binding_mutation_suite import MUTANTS, ROOT, PIPELINE_TEST

OUT = ROOT / "tests/differential/HIR_MULTI_BINDING_MUTATION_RECONCILIATION-2026-12-10.toml"


def quote(value):
    return '"' + value.replace("\\", "\\\\").replace('"', '\\"').replace("\n", "\\n") + '"'


def write(rows):
    lines = ["version = 1", 'date = "2026-12-10"', f"total = {len(MUTANTS)}", f"completed = {len(rows)}", "",
             "# KILLED requires one target test to run and fail by assertion; baseline workspace suite passed."]
    for row in rows:
        lines += ["", "[[mutant]]"]
        for key in ("id", "file", "rule", "test", "status", "classification", "command", "detail"):
            if key in row:
                lines.append(f"{key} = {quote(str(row[key]))}")
        if "exit_code" in row:
            lines.append(f"exit_code = {row['exit_code']}")
    lines += ["", "[summary]"]
    for status in ("KILLED", "SURVIVED", "INVALID", "EQUIVALENT"):
        lines.append(f"{status.lower()} = {sum(row['status'] == status for row in rows)}")
    lines.append(f"score_denominator = {sum(row['status'] in {'KILLED', 'SURVIVED'} for row in rows)}")
    OUT.write_text("\n".join(lines) + "\n")


def main():
    rows = []
    with tempfile.TemporaryDirectory(prefix="hir-mut-reconcile-", dir=ROOT) as tmp:
        copy = Path(tmp) / "workspace"
        shutil.copytree(ROOT, copy, ignore=shutil.ignore_patterns("target", ".git", "hir-mut-reconcile-*"))
        for mid, rel, old, new, test, rule in MUTANTS:
            path = copy / rel
            source = path.read_text()
            occurrences = source.count(old)
            row = dict(id=mid, file=rel, rule=rule, test=test)
            if occurrences != 1:
                row.update(status="INVALID", classification="mutation anchor not unique", detail=f"anchor_count={occurrences}")
            else:
                path.write_text(source.replace(old, new, 1))
                command = (["cargo", "test", "-p", "vie-compiler", "--test", "pipeline", test]
                           if test == PIPELINE_TEST else ["cargo", "test", "-p", "vie-compiler", "--lib", test])
                result = subprocess.run(command, cwd=copy, text=True, stdout=subprocess.PIPE,
                                        stderr=subprocess.STDOUT, timeout=300)
                output = result.stdout
                ran_one = "running 1 test" in output and "test result:" in output
                compile_error = "could not compile" in output or "error[E" in output
                failed_test = ("test result: FAILED" in output and "panicked at" in output
                               and ("assertion" in output or "mismatch=" in output))
                if compile_error or not ran_one:
                    status, classification = "INVALID", "compile or harness failure"
                elif result.returncode == 0:
                    status, classification = "SURVIVED", "mutated assertion passed"
                elif failed_test:
                    status, classification = "KILLED", "target test ran and failed after mutation; baseline workspace test passed"
                else:
                    status, classification = "INVALID", "non-assertion test or harness failure"
                evidence = "\n".join(output.splitlines()[-24:])[-2800:]
                row.update(status=status, classification=classification, exit_code=result.returncode,
                           command=" ".join(command), detail=evidence)
                path.write_text(source)
            rows.append(row)
            print(f"{mid} {row['status']} {row.get('classification', '')}", flush=True)
            write(rows)
    write(rows)


if __name__ == "__main__":
    main()
