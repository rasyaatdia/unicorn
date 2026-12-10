#!/usr/bin/env python3
"""Re-execute the recorded P2.5 manual mutants in a disposable workspace copy."""
from pathlib import Path
import runpy
import shutil
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[2]
OUT = ROOT / "tests/differential/P2.6_MUTATION_RERUN.toml"
MUTANTS = runpy.run_path(str(ROOT / "tests/differential/mutation_suite.py"))["MUTANTS"]
TEST_ID = {
    "MUT-001": "DIFF-PIPE-012", "MUT-002": "DIFF-PIPE-014",
    "MUT-003": "DIFF-PIPE-002", "MUT-004": "DIFF-PIPE-002",
    "MUT-005": "DIFF-PIPE-019", "MUT-006": "DIFF-PIPE-013",
    "MUT-007": "DIFF-PIPE-010", "MUT-008": "DIFF-PIPE-016",
    "MUT-009": "P2-REG-001", "MUT-010": "DIFF-PIPE-007",
    "MUT-011": "DIFF-PIPE-008", "MUT-012": "P2-REG-002",
    "MUT-013": "P2-REG-003", "MUT-014": "DIFF-CLEAN-001",
    "MUT-015": "DIFF-CFG-269", "MUT-016": "DIFF-CFG-001",
    "MUT-017": "DIFF-PIPE-006", "MUT-018": "P2-REG-004",
}

def quote(value):
    return '"' + value.replace('\\', '\\\\').replace('"', '\\"').replace('\n', ' | ') + '"'

def save(results):
    killed = sum(r["status"] == "KILLED" for r in results)
    survived = sum(r["status"] == "SURVIVED" for r in results)
    invalid = sum(r["status"] == "INVALID" for r in results)
    lines = ["rerun_version = 1", f"total = {len(results)}", ""]
    for item in results:
        lines += ["[[mutant]]", f"id = {quote(item['id'])}", f"test_id = {quote(item['test_id'])}",
                  f"command = {quote(item['command'])}", f"status = {quote(item['status'])}",
                  f"evidence = {quote(item['evidence'])}", ""]
    lines += ["[summary]", f"killed = {killed}", f"survived = {survived}", f"invalid = {invalid}",
              f"denominator = {killed + survived}", f"score = {quote(f'{killed}/{killed + survived}')}"]
    OUT.write_text("\n".join(lines) + "\n")

results = []
with tempfile.TemporaryDirectory(prefix="unicorn-p26-mutants-", dir=ROOT) as td:
    workspace = Path(td) / "workspace"
    shutil.copytree(ROOT, workspace, ignore=shutil.ignore_patterns("target", ".git", "unicorn-p26-mutants-*"))
    for mid, relative, old, new, test, rule in MUTANTS:
        source = workspace / relative
        baseline = source.read_text()
        count = baseline.count(old)
        command = (f"cargo test -p vie-compiler --lib {test}" if test.startswith("bounded_") else
                   f"cargo test -p vie-compiler --test pipeline {test}" if test.startswith(("p24_", "loan_conflicts_")) else
                   f"cargo test -p vie-compiler --lib {test}")
        if count != 1:
            status, evidence = "INVALID", f"expected one mutation anchor; found {count}"
        else:
            source.write_text(baseline.replace(old, new, 1))
            result = subprocess.run(command, cwd=workspace, shell=True, text=True,
                                    stdout=subprocess.PIPE, stderr=subprocess.STDOUT, timeout=300)
            out = result.stdout
            if "could not compile" in out or "running 1 test" not in out:
                status = "INVALID"
            elif "test result: FAILED" in out and result.returncode != 0:
                status = "KILLED"
            elif "test result: ok. 1 passed" in out and result.returncode == 0:
                status = "SURVIVED"
            else:
                status = "INVALID"
            evidence = f"exit={result.returncode}; " + out[-1000:]
            source.write_text(baseline)
        record = {"id": mid, "test_id": TEST_ID[mid], "command": command,
                  "status": status, "evidence": evidence}
        results.append(record)
        save(results)
        print(f"{mid} {status} ({TEST_ID[mid]})", flush=True)
print(f"wrote {OUT}")
