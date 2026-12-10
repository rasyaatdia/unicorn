#!/usr/bin/env python3
"""Rerun recorded P2.5 mutants without overwriting either historical archive."""
from pathlib import Path
import shutil
import subprocess
import tempfile
import tomllib

import mutation_suite

ROOT = Path(__file__).resolve().parents[2]
OUT = ROOT / "tests/differential/PERIFY-MUTATION-INVENTORY-RERUN-2026-12-11-FINAL-RERUN-2.toml"
ARCHIVE = tomllib.loads((ROOT / "tests/differential/MUTATION_RESULTS.toml").read_text())
P26 = tomllib.loads((ROOT / "tests/differential/P2.6_MUTATION_RERUN.toml").read_text())
OLD = {row["id"]: row["status"] for row in ARCHIVE["mutation"]}
PREVIOUS = {row["id"]: row["status"] for row in P26["mutant"]}


def q(s):
    return '"' + str(s).replace("\\", "\\\\").replace('"', '\\"').replace("\n", "\\n") + '"'


def save(rows):
    lines = ['version = 1', 'date = "2026-12-11"', 'source_inventory = "tests/differential/mutation_suite.py; 18 recorded mutants"', f'total = {len(mutation_suite.MUTANTS)}', f'completed = {len(rows)}', '']
    for r in rows:
        lines += ['', '[[mutant]]']
        for key in ("id", "file", "rule", "test", "command", "historical_p25", "historical_p26", "category", "assertion_failure"):
            lines.append(f'{key} = {q(r[key])}')
        lines.append(f'exit_status = {r["exit_status"]}')
        lines.append(f'output_tail = {q(r["output_tail"])}')
    lines += ['', '[summary]']
    for cat in ("KILLED", "SURVIVED", "INVALID", "EQUIVALENT", "HARNESS_ERROR"):
        lines.append(f'{cat.lower()} = {sum(r["category"] == cat for r in rows)}')
    OUT.write_text("\n".join(lines) + "\n")


def main():
    results = []
    with tempfile.TemporaryDirectory(prefix="perify-inventory-audit-", dir=ROOT) as td:
        work = Path(td) / "workspace"
        shutil.copytree(ROOT, work, ignore=shutil.ignore_patterns("target", ".git", "perify-inventory-audit-*", "__pycache__"))
        for mid, rel, old, new, test, rule in mutation_suite.MUTANTS:
            source = work / rel
            original = source.read_text()
            hits = original.count(old)
            if hits != 1:
                category, exit_status, assertion = "INVALID", -1, f"mutation anchor count {hits}, expected 1"
                tail = ""
                command = []
            else:
                source.write_text(original.replace(old, new, 1))
                command = (["cargo", "test", "-p", "vie-compiler", "--lib", test]
                           if test.startswith("bounded_") else
                           ["cargo", "test", "-p", "vie-compiler", "--test", "pipeline", test]
                           if test.startswith(("p24_", "loan_conflicts_")) else
                           ["cargo", "test", "-p", "vie-compiler", "--lib", test])
                run = subprocess.run(command, cwd=work, text=True, stdout=subprocess.PIPE,
                                     stderr=subprocess.STDOUT, timeout=300)
                output = run.stdout
                exit_status = run.returncode
                if "could not compile" in output or "error[E" in output:
                    category, assertion = "INVALID", "mutation did not produce a buildable program"
                elif "running 1 test" not in output or "test result:" not in output:
                    category, assertion = "HARNESS_ERROR", "target test did not run exactly once"
                elif run.returncode == 0 and "test result: ok. 1 passed" in output:
                    category, assertion = "SURVIVED", "target test passed under mutation"
                elif run.returncode != 0 and "test result: FAILED" in output:
                    out_lines = output.splitlines()
                    panic_at = next((i for i, line in enumerate(out_lines) if "panicked at" in line), None)
                    assertion = " | ".join(line.strip() for line in out_lines[panic_at:panic_at + 5]) if panic_at is not None else "target test reported failure without panic evidence"
                    # A single linked target test ran and reported FAILED. Its panic is the
                    # assertion/expected-behavior failure, including assert! with custom text.
                    category = "KILLED" if panic_at is not None else "HARNESS_ERROR"
                else:
                    category, assertion = "HARNESS_ERROR", "unclassified Cargo/test termination"
                tail = "\n".join(output.splitlines()[-28:])[-3500:]
                source.write_text(original)
            row = dict(id=mid,file=rel,rule=rule,test=test,command=" ".join(command),
                       historical_p25=OLD.get(mid,"MISSING"),historical_p26=PREVIOUS.get(mid,"MISSING"),
                       category=category,exit_status=exit_status,assertion_failure=assertion,output_tail=tail)
            results.append(row)
            save(results)
            print(f"{mid} {category} exit={exit_status}", flush=True)
    save(results)


if __name__ == "__main__":
    main()
