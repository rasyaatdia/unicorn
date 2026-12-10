#!/usr/bin/env python3
"""Validate stable P2.4 case IDs, evidence references, and recorded counts."""
from collections import Counter
from pathlib import Path
import re
import tomllib

ROOT = Path(__file__).resolve().parents[2]
MANIFEST = ROOT / "tests/differential/MANIFEST.toml"
GENERATOR = ROOT / "tests/differential/GENERATOR.toml"
REQUIRED = {
    "id", "kind", "expect_decision", "expect_diagnostics",
    "observed_decision", "observed_diagnostics", "status", "source_test", "notes",
}
ALLOWED_STATUS = {"VERIFIED", "PARTIAL", "NOT TESTED", "UNKNOWN", "IMPLEMENTED", "DEPRECATED"}
EXPECTED_COUNTS = {
    "loan_flow_cfg_state": 777,
    "linear_borrow_semantics": 182,
    "reborrow_and_suspension": 10,
    "pipeline_borrow_regression": 19,
    "pipeline_scope_cleanup": 9,
}

manifest = tomllib.loads(MANIFEST.read_text())
generator = tomllib.loads(GENERATOR.read_text())
workspace = tomllib.loads((ROOT / "Cargo.toml").read_text())
assert manifest["unicorn_version"] == workspace["workspace"]["package"]["version"]
cases = manifest["case"]
ids = [case["id"] for case in cases]
assert len(ids) == len(set(ids)), "duplicate case ID"
assert len(cases) == manifest["case_count"]
counts = Counter(case["kind"] for case in cases)
assert counts == Counter(EXPECTED_COUNTS), (counts, EXPECTED_COUNTS)

for case in cases:
    missing = REQUIRED - case.keys()
    assert not missing, f"{case['id']} missing fields {sorted(missing)}"
    assert case["status"] in ALLOWED_STATUS, f"invalid status in {case['id']}"
    assert case["expect_decision"] != "accept" or not case["expect_diagnostics"], case["id"]
    assert case["observed_decision"] != "accept" or not case["observed_diagnostics"], case["id"]
    # A diagnostic mismatch is allowed only when the decision still agrees.
    if case["expect_diagnostics"] != case["observed_diagnostics"]:
        assert case["expect_decision"] == case["observed_decision"], case["id"]
        assert case["status"] == "PARTIAL", case["id"]
    elif case["status"] in {"VERIFIED", "PARTIAL"}:
        assert case["status"] == "VERIFIED", case["id"]
    source_ref, separator, test_name = case["source_test"].partition("::")
    assert separator and test_name, f"bad source_test in {case['id']}"
    source_path = ROOT / source_ref
    assert source_path.is_file(), f"missing source {source_ref} for {case['id']}"
    assert test_name in source_path.read_text(), f"missing test {test_name} for {case['id']}"
    assert re.fullmatch(r"DIFF-[A-Z]+-\d{3}", case["id"]), f"unstable ID form: {case['id']}"

# Preserve P2.5 variance as historical data, while validating current observed state dynamically.
semantic_cases = [case for case in cases if case["kind"] in {"linear_borrow_semantics", "reborrow_and_suspension"}]
current_mismatches = [case for case in semantic_cases if case["expect_diagnostics"] != case["observed_diagnostics"]]
baseline_variances = [case for case in semantic_cases if "p2_5_observed_diagnostics" in case and case["p2_5_observed_diagnostics"] != case["expect_diagnostics"]]
assert len(baseline_variances) == 12
for case in baseline_variances:
    assert case.get("classification") == "KNOWN_DIAGNOSTIC_VARIANCE", case["id"]
    assert case.get("rationale") and case.get("tracking_reference") == "NOT RECORDED", case["id"]
    assert case.get("source_pattern") and case.get("resolution_status") == "OPEN_DIAGNOSTIC_VARIANCE", case["id"]
    assert case["p2_5_observed_diagnostics"] == ["VUE-PERIFY-001"], case["id"]
    assert case["p2_5_status"] == "PARTIAL", case["id"]
    assert case.get("expected_diagnostic_rule") in {"VUE-LOAN-014", "VUE-LOAN-015"}, case["id"]

assert counts["loan_flow_cfg_state"] == generator["state_flow_cfg"]["total_executed"]
assert counts["linear_borrow_semantics"] == generator["linear_semantics"]["total_executed"]
assert counts["reborrow_and_suspension"] == generator["reborrow_scenarios"]["total_executed"]
assert counts["pipeline_borrow_regression"] + counts["pipeline_scope_cleanup"] == generator["pipeline_regressions"]["total_executed"]
semantic_cases = [case for case in cases if case["kind"] in {"linear_borrow_semantics", "reborrow_and_suspension"}]
assert len(semantic_cases) == 192
assert sum(c["expect_decision"] == "reject" and c["observed_decision"] == "accept" for c in semantic_cases) == 0
assert sum(c["expect_decision"] == "accept" and c["observed_decision"] == "reject" for c in semantic_cases) == 0
assert sum(c.get("p2_5_status") == "PARTIAL" for c in semantic_cases) == 12
for case in semantic_cases:
    current_diagnostic_mismatch = case["expect_diagnostics"] != case["observed_diagnostics"]
    if case["observed_decision"] in {"accept", "reject"}:
        assert case["status"] == ("PARTIAL" if current_diagnostic_mismatch else "VERIFIED"), case["id"]
for prefix, total in [("DIFF-CFG", 777), ("DIFF-LIN", 182), ("DIFF-REB", 10), ("DIFF-PIPE", 19), ("DIFF-CLEAN", 9)]:
    numbers = sorted(int(case_id.rsplit("-", 1)[1]) for case_id in ids if case_id.startswith(prefix + "-"))
    assert numbers == list(range(1, total + 1)), f"non-contiguous {prefix} IDs"
source_text = (ROOT / "crates/vie-compiler/src/perify/loan_oracle.rs").read_text()
assert 'STATE_FLOW_GENERATOR_VERSION: &str = "p2.3-v1"' in source_text
assert 'SEMANTIC_GENERATOR_VERSION: &str = "p2.4-v1"' in source_text
assert generator["state_flow_cfg"]["generator_version"] == "p2.3-v1"
assert generator["linear_semantics"]["generator_version"] == "p2.4-v1"
status_text = (ROOT / "docs/STATUS.md").read_text()
for fact in ["192 differential event sequences", "0 false acceptance", "0 false rejection", "12 diagnostic category mismatch", "777 CFG state-flow comparisons"]:
    assert fact in status_text, f"STATUS.md missing {fact}"
assert "73 lulus, 0 gagal, 0 dilewati" in status_text
assert sum(6**length for length in range(4)) == generator["state_flow_cfg"]["sequence_count_per_template"]
assert generator["state_flow_cfg"]["sequence_count_per_template"] * len(generator["state_flow_cfg"]["cfg_templates"]) == 777
assert (1 + 9 + 9**2) * 2 == generator["linear_semantics"]["total_generated"]

assert manifest["execution"]["cargo_test_workspace"] == "PASS"
assert manifest["execution"]["cargo_fmt_check"] == "PASS"
assert manifest["execution"]["cargo_clippy"] == "PASS"
assert manifest["execution"]["native_integration"] == "PASS"
assert manifest["execution"]["android_aarch64_smoke"] == "PASS"

mutation_file = ROOT / "tests/differential/MUTATION_RESULTS.toml"
mutations = tomllib.loads(mutation_file.read_text())
mutation_ids = [item["id"] for item in mutations["mutation"]]
assert len(mutation_ids) == len(set(mutation_ids)) == mutations["total"]
assert all(item["status"] in {"KILLED", "SURVIVED", "EQUIVALENT", "INVALID", "DISCARDED", "NOT_EXECUTED"} for item in mutations["mutation"])
assert mutations["summary"]["killed"] == sum(item["status"] == "KILLED" for item in mutations["mutation"])
assert mutations["summary"]["denominator"] == sum(item["status"] in {"KILLED", "SURVIVED"} for item in mutations["mutation"])
assert mutations["summary"]["survived"] == sum(item["status"] == "SURVIVED" for item in mutations["mutation"])
assert mutations["summary"]["invalid"] == sum(item["status"] == "INVALID" for item in mutations["mutation"])
assert mutations["summary"]["equivalent"] == sum(item["status"] == "EQUIVALENT" for item in mutations["mutation"])
assert all(item["evidence"] and item["test"] for item in mutations["mutation"])

prefix_counts = Counter(case_id.rsplit("-", 1)[0] for case_id in ids)
assert prefix_counts == Counter({
    "DIFF-CFG": 777, "DIFF-LIN": 182, "DIFF-REB": 10,
    "DIFF-PIPE": 19, "DIFF-CLEAN": 9,
})
print(f"validated {len(cases)} unique cases; {dict(counts)}")

# P2.6 diagnostic transition contract: current is PASS, target is a warning,
# unrecognized/missing diagnostics require review, and acceptance is critical.
def diagnostic_transition(decision, diagnostic, current, target):
    if decision == "ACCEPT":
        return "FAIL_CRITICAL"
    if decision != "REJECT" or diagnostic is None:
        return "UNKNOWN"
    if diagnostic in (None, "UNKNOWN", "NOT RECORDED", ""):
        return "UNKNOWN"
    if diagnostic == current:
        return "PASS_CURRENT"
    if diagnostic == target:
        return "EXPECTED_DIAGNOSTIC_TRANSITION_DETECTED"
    return "FAIL_NEEDS_REVIEW"


assert diagnostic_transition("REJECT", "VUE-PERIFY-001", "VUE-PERIFY-001", "VUE-LOAN-014") == "PASS_CURRENT"
assert diagnostic_transition("REJECT", "VUE-LOAN-014", "VUE-PERIFY-001", "VUE-LOAN-014") == "EXPECTED_DIAGNOSTIC_TRANSITION_DETECTED"
assert diagnostic_transition("REJECT", "VUE-LOAN-099", "VUE-PERIFY-001", "VUE-LOAN-014") == "FAIL_NEEDS_REVIEW"
assert diagnostic_transition("ACCEPT", None, "VUE-PERIFY-001", "VUE-LOAN-014") == "FAIL_CRITICAL"
assert diagnostic_transition("REJECT", None, "VUE-PERIFY-001", "VUE-LOAN-014") == "UNKNOWN"
assert diagnostic_transition("REJECT", "UNKNOWN", "VUE-PERIFY-001", "VUE-LOAN-014") == "UNKNOWN"

transition_counts = Counter()
transition_cases = [case for case in cases if "expected_current" in case]
assert len(transition_cases) == 12
for case in transition_cases:
    assert case["expected_decision"] == "REJECT", case["id"]
    assert case["expected_current"] == "VUE-PERIFY-001", case["id"]
    assert case["expected_target"] == case["expected_diagnostic_rule"], case["id"]
    assert case["observed_diagnostics"] == [case["observed_diagnostic"]], case["id"]
    state = diagnostic_transition(
        case["observed_decision"].upper(),
        case["observed_diagnostic"],
        case["expected_current"],
        case["expected_target"],
    )
    assert state == case["transition_status"], (case["id"], state, case["transition_status"])
    if state == "EXPECTED_DIAGNOSTIC_TRANSITION_DETECTED":
        print(f"WARNING {case['id']}: target diagnostic observed; verify manually, then update manifest explicitly")
    elif state.startswith("FAIL") or state == "UNKNOWN":
        raise SystemExit(f"{state} diagnostic transition for {case['id']}; manual audit required")
    transition_counts[state] += 1

# Verify the isolated production checker inventory and diagnostic values.
loan_cases = [c for c in cases if "independent_loan_test_id" in c]
loan_ids = [c["independent_loan_test_id"] for c in loan_cases]
assert len(loan_cases) == 12 and len(loan_ids) == len(set(loan_ids))
assert loan_ids == [f"DIFF-LOAN-{index:03}" for index in range(1, 13)]
assert not (set(loan_ids) & set(ids))
for case in loan_cases:
    source_ref, separator, test_name = case["independent_loan_source_test"].partition("::")
    assert separator and (ROOT / source_ref).is_file() and test_name in (ROOT / source_ref).read_text(), case["id"]
for case in loan_cases:
    assert case["loan_checker_decision"] == "REJECT", case["id"]
    assert case["loan_checker_diagnostic"] == case["expected_target"], case["id"]
    assert case["loan_checker_status"] == "LOAN_CHECKER_REJECTS_EXPECTED", case["id"]
print(f"diagnostic transitions {dict(transition_counts)}; independent loan cases {len(loan_cases)}")

# Inventory records stay traceable to a stable case/test ID and to a real source test.
supporting = tomllib.loads(MANIFEST.read_text()).get("supporting_test", [])
support_ids = [item["id"] for item in supporting]
assert len(support_ids) == len(set(support_ids))
for item in supporting:
    src, sep, name = item["source_test"].partition("::")
    assert sep and (ROOT / src).is_file() and name in (ROOT / src).read_text(), item["id"]
valid_test_ids = set(ids) | set(support_ids)
assert not (set(loan_ids) & set(support_ids))
for mutant in mutations["mutation"]:
    required_mutant = {"name", "source_location", "description", "reason_created", "expected_behavior", "actual_behavior", "test_id", "status_reason", "valid", "executed"}
    assert required_mutant <= mutant.keys(), mutant["id"]
    assert mutant["test_id"] in valid_test_ids, (mutant["id"], mutant["test_id"])
    assert mutant["valid"] and mutant["executed"], mutant["id"]
    assert mutant["status"] == "KILLED" and "test result: FAILED" in mutant["evidence"], mutant["id"]
    assert "could not compile" not in mutant["evidence"], mutant["id"]
assert mutations["inventory_history"]["prior_or_external_mutation_history"] == "UNKNOWN_HISTORY"
assert mutations["inventory_history"]["prior_or_external_total"] == "UNKNOWN"
assert mutations["inventory_history"]["recorded_inventory_total"] == len(mutations["mutation"])
assert len(mutations["mutation"]) == len(__import__("runpy").run_path(str(ROOT / "tests/differential/mutation_suite.py"))["MUTANTS"])
rerun = tomllib.loads((ROOT / "tests/differential/P2.6_MUTATION_RERUN.toml").read_text())
rerun_ids = [item["id"] for item in rerun["mutant"]]
assert rerun_ids == mutation_ids, "P2.6 rerun must include every recorded mutant in stable order"
assert rerun["total"] == len(rerun_ids) == 18
assert rerun["summary"]["killed"] + rerun["summary"]["survived"] == rerun["summary"]["denominator"]
for item in rerun["mutant"]:
    assert item["status"] in {"KILLED", "SURVIVED", "EQUIVALENT", "INVALID", "DISCARDED", "NOT_EXECUTED"}
    assert item["test_id"] in valid_test_ids
    if item["status"] == "KILLED":
        assert "test result: FAILED" in item["evidence"] and "could not compile" not in item["evidence"]
for original in mutations["mutation"]:
    result = next(item for item in rerun["mutant"] if item["id"] == original["id"])
    assert original["p2_6_rerun_status"] == result["status"]
    assert original["p2_6_rerun_test_id"] == result["test_id"]
    assert original["p2_6_rerun_evidence"] == "tests/differential/P2.6_MUTATION_RERUN.toml"
print(f"P2.6 mutation rerun {rerun['summary']}")
