#!/usr/bin/env python3
"""Validate stable mega-milestone feature/test/case/mutation contract records."""
from pathlib import Path
import re
import tomllib

ROOT = Path(__file__).resolve().parents[2]
contract = tomllib.loads((ROOT / "VERIFICATION_CONTRACT.toml").read_text())
manifest = tomllib.loads((ROOT / "tests/differential/MANIFEST.toml").read_text())
required = {"feature_id", "test_id", "case_id", "denominator", "expected_result", "actual_result", "evidence_path", "status"}
assert contract["contract_version"] == 2
assert contract["status"] in {"PARTIAL", "PASS", "BLOCKED"}
assert len(contract["gate"]) == 6
assert len(contract["feature"]) == contract["mega_milestone"]["feature_denominator"] == 45
assert len(contract["test"]) == 11
assert len(contract["case_set"]) == 6
assert len(contract["semantic_category"]) == contract["actual"]["cleanup_place_categories"] == 16
assert len(contract["mutation_case"]) == contract["actual"]["mutation_inventory_denominator"] == 45

def unique(rows, key):
    ids = [row[key] for row in rows]
    assert len(ids) == len(set(ids)), f"duplicate {key}"

unique(contract["gate"], "gate_id")
unique(contract["feature"], "feature_id")
unique(contract["test"], "test_id")
unique(contract["case_set"], "case_id")
unique(contract["mutation_case"], "mutation_id")
all_rows = contract["gate"] + contract["feature"] + contract["test"] + contract["case_set"] + contract["semantic_category"]
for row in all_rows:
    assert required <= row.keys(), (row.get("feature_id", row.get("gate_id", row.get("test_id"))), required - row.keys())
    assert row["denominator"] > 0
    assert row["expected_result"] and row["actual_result"] and row["status"]
    evidence = row["evidence_path"]
    for path in evidence if isinstance(evidence, list) else [evidence]:
        rel = path.split("::", 1)[0]
        assert (ROOT / rel).exists(), f"missing evidence {path}"

for row in contract["mutation_case"]:
    assert {"mutation_id", "inventory_id", "feature_id", "test_id", "case_id", "denominator", "expected_result", "actual_result", "evidence_path", "source_path", "test_name", "status"} <= row.keys()
    assert row["actual_result"] in {"KILLED", "SURVIVED", "INVALID", "EQUIVALENT", "HARNESS_ERROR"}
    assert row["expected_result"] == "KILLED"
    assert (ROOT / row["evidence_path"]).is_file()
    assert (ROOT / row["source_path"]).is_file()

counts = {kind: sum(case["kind"] == kind for case in manifest["case"]) for kind in {
    "loan_flow_cfg_state", "linear_borrow_semantics", "reborrow_and_suspension",
    "pipeline_borrow_regression", "pipeline_scope_cleanup"}}
assert sum(counts.values()) == contract["mega_milestone"]["manifest_case_denominator"] == manifest["case_count"] == 997
assert contract["actual"]["oracle_cases"] == counts["loan_flow_cfg_state"] + counts["linear_borrow_semantics"] + counts["reborrow_and_suspension"] + 340 == 1309
mix = tomllib.loads((ROOT / "tests/differential/PERIFY-MEGA-ORACLE-CASES-2026-12-11.toml").read_text())
assert mix["case_count"] == len(mix["case"]) == contract["actual"]["combined_ownership_place_loan_cases"] == 340
assert len({row["id"] for row in mix["case"]}) == 340
assert all(row["expected_result"] in {"ACCEPT", "REJECT"} and row["actual_result"] == row["expected_result"] and row["status"] == "PASS" for row in mix["case"])
assert all(row["expected_result"] == row["actual_result"] and row["status"] == "PASS" for row in mix["case"])
assert (mix["accepted"], mix["rejected"]) == (60, 280)
assert len(contract["case_set"]) == 6
assert len(contract["semantic_category"]) == contract["actual"]["cleanup_place_categories"] == 16
assert len({case["id"] for case in manifest["case"]}) == manifest["case_count"]
assert contract["actual"]["mutation_killed"] == sum(row["actual_result"] == "KILLED" for row in contract["mutation_case"])
assert contract["actual"]["mutation_survived"] == sum(row["actual_result"] == "SURVIVED" for row in contract["mutation_case"])
assert contract["actual"]["mutation_invalid"] == sum(row["actual_result"] == "INVALID" for row in contract["mutation_case"])
assert contract["actual"]["mutation_harness_error"] == sum(row["actual_result"] == "HARNESS_ERROR" for row in contract["mutation_case"])
assert contract["actual"]["mutation_equivalent"] == sum(row["actual_result"] == "EQUIVALENT" for row in contract["mutation_case"])
assert [row["gate_id"] for row in contract["gate"]] == [f"GATE-{name}" for name in ["LOWER-01", "ORACLE-02", "EQUIV-03", "CLEAN-PLACE-04", "QUALITY-05", "NOFALLBACK-06"]]
print(f"mega contract PASS: {len(contract['feature'])} features, {manifest['case_count']} stable cases, {len(contract['mutation_case'])} individual mutants, 6 gates")
