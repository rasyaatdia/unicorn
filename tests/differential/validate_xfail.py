#!/usr/bin/env python3
"""Validate known-bug XFAIL/XPASS transitions and diagnostic allowlists."""
from pathlib import Path
import tomllib

ROOT = Path(__file__).resolve().parents[2]

def classify_known_bug(observed, observed_current, expected_correct):
    if observed == observed_current:
        return "XFAIL"
    if observed == expected_correct:
        return "XPASS"
    return "FAIL"


# Exercise all three transitions even though the current manifest has no known bugs.
assert classify_known_bug(("reject", ["OLD"]), ("reject", ["OLD"]), ("accept", [])) == "XFAIL"
assert classify_known_bug(("accept", []), ("reject", ["OLD"]), ("accept", [])) == "XPASS"
assert classify_known_bug(("reject", ["NEW"]), ("reject", ["OLD"]), ("accept", [])) == "FAIL"

manifest = tomllib.loads((ROOT / "tests/differential/MANIFEST.toml").read_text())
results = []
transitions = []
for case in manifest["case"]:
    classification = case.get("classification")
    if classification == "KNOWN_BUG":
        required = {"observed_current", "expected_correct", "rationale", "source_test"}
        assert required <= case.keys(), f"incomplete KNOWN_BUG: {case['id']}"
        observed = (case["observed_decision"], case["observed_diagnostics"])
        old = (case["observed_current"]["decision"], case["observed_current"]["diagnostics"])
        correct = (case["expected_correct"]["decision"], case["expected_correct"]["diagnostics"])
        state = classify_known_bug(observed, old, correct)
        if state == "FAIL":
            raise SystemExit(f"FAIL unexpected known-bug result: {case['id']} observed={observed}")
        results.append((case["id"], state))
    elif classification == "KNOWN_DIAGNOSTIC_VARIANCE":
        required = {"expected_current", "expected_target", "observed_diagnostic", "expected_decision", "transition_status"}
        assert required <= case.keys(), f"incomplete diagnostic transition case {case['id']}"
        assert case["expected_diagnostic_rule"] in case["expect_diagnostics"], case["id"]
        observed = case["observed_diagnostic"]
        if case["observed_decision"] != "reject":
            raise SystemExit(f"FAIL_CRITICAL {case['id']}: normal pipeline accepted the sequence")
        if observed == case["expected_current"]:
            state = "PASS_CURRENT"
        elif observed == case["expected_target"]:
            state = "EXPECTED_DIAGNOSTIC_TRANSITION_DETECTED"
            print(f"WARNING {case['id']}: expected target diagnostic detected; audit manually before updating manifest")
        elif observed in {"UNKNOWN", "NOT RECORDED", ""}:
            state = "UNKNOWN"
            raise SystemExit(f"UNKNOWN {case['id']}: diagnostic was not determined")
        else:
            state = "FAIL_NEEDS_REVIEW"
            raise SystemExit(f"FAIL unrecognized diagnostic {case['id']}: {observed}")
        assert state == case["transition_status"], (case["id"], state, case["transition_status"])
        transitions.append((case["id"], state))
        if state == "PASS_CURRENT":
            results.append((case["id"], "DIAGNOSTIC_VARIANCE"))
print(f"XFAIL={sum(state == 'XFAIL' for _, state in results)} XPASS={sum(state == 'XPASS' for _, state in results)} current_variance={sum(state == 'DIAGNOSTIC_VARIANCE' for _, state in results)} target_transition={sum(state == 'EXPECTED_DIAGNOSTIC_TRANSITION_DETECTED' for _, state in transitions)}")
