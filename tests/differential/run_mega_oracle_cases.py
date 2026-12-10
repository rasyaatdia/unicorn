#!/usr/bin/env python3
"""Run the two-owner ownership/place/loan oracle and preserve every case result."""
from pathlib import Path
import json
import re
import subprocess

ROOT = Path(__file__).resolve().parents[2]
OUT = ROOT / "tests/differential/PERIFY-MEGA-ORACLE-CASES-2026-12-11.toml"
COMMAND = ["cargo", "test", "-p", "vie-compiler", "--lib", "independent_two_owner_model_checks_binding_and_loan_isolation", "--", "--nocapture"]
run = subprocess.run(COMMAND, cwd=ROOT, text=True, stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
pattern = re.compile(r"MEGA_ORACLE_CASE (ORACLE-MIX-\d{3}) expected=(ACCEPT|REJECT) actual=(ACCEPT|REJECT) status=(PASS|FAIL)")
rows = pattern.findall(run.stdout)
summary = re.search(r"MEGA_ORACLE_SUMMARY cases=(\d+) accepted=(\d+) rejected=(\d+)", run.stdout)
expected_ids = [f"ORACLE-MIX-{index:03}" for index in range(340)]
assert run.returncode == 0, run.stdout[-5000:]
assert summary and tuple(map(int, summary.groups())) == (340, 60, 280), run.stdout[-2000:]
assert [row[0] for row in rows] == expected_ids, f"expected 340 ordered unique cases, got {len(rows)}"
assert all(expected == actual and status == "PASS" for _, expected, actual, status in rows)
lines = [
    'artifact_version = 1',
    'date = "2026-12-11"',
    'feature_id = "FEAT-PERIFY-CROSSCUT"',
    'test_id = "TEST-ORACLE-MIX-001"',
    'command = ' + json.dumps(" ".join(COMMAND)),
    f'exit_status = {run.returncode}',
    'case_count = 340',
    'accepted = 60',
    'rejected = 280',
    'generation = "all ordered 3-event sequences over 10 events with at least one borrow and one owner move; plus 4 explicit reborrow/order cases"',
    'bound = "exactly 3 events per generated sequence; no path pruning"',
    'evidence_path = "crates/vie-compiler/src/perify/loan_oracle.rs::independent_two_owner_model_checks_binding_and_loan_isolation"',
    '',
]
for case_id, expected, actual, status in rows:
    lines += [
        '[[case]]', f'id = {json.dumps(case_id)}',
        f'expected_result = {json.dumps(expected)}',
        f'actual_result = {json.dumps(actual)}',
        f'status = {json.dumps(status)}',
        'denominator = 340',
        'evidence_path = "crates/vie-compiler/src/perify/loan_oracle.rs"',
        '',
    ]
OUT.write_text("\n".join(lines))
print(f"saved {len(rows)} individual oracle outcomes to {OUT.relative_to(ROOT)}")
