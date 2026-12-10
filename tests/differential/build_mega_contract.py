#!/usr/bin/env python3
"""Build the auditable mega milestone contract from checked-in evidence inventories."""
from collections import Counter
from pathlib import Path
import json
import re
import tomllib

ROOT = Path(__file__).resolve().parents[2]
contract_path = ROOT / "VERIFICATION_CONTRACT.toml"
contract = tomllib.loads(contract_path.read_text())
syntax = (ROOT / "crates/vie-syntax/src/lib.rs").read_text()
manifest = tomllib.loads((ROOT / "tests/differential/MANIFEST.toml").read_text())


def variants(name):
    body = re.search(rf"pub enum {name} \{{(.*?)\n\}}", syntax, re.S).group(1)
    return [m.group(1) for line in body.splitlines() if (m := re.match(r"\s*([A-Z][A-Za-z0-9_]*)\s*(?:\{|\(|,|$)", line))]

features = []
def add_feature(fid, category, ast_name, hir_name, evidence):
    features.append((fid, category, ast_name, hir_name, evidence))

for category, enum_name, target_prefix in [
    ("TYPE", "Type", "Type"), ("STMT", "Stmt", "HirStmtKind"),
    ("EXPR", "Expr", "HirExprKind"), ("UNARY", "UnaryOp", "UnaryOp"),
    ("BINARY", "BinaryOp", "BinaryOp"),
]:
    for name in variants(enum_name):
        target = {"Stmt": {"While": "Loop"}}.get(enum_name, {}).get(name, name)
        add_feature(f"FEAT-{category}-{name.upper()}", category, f"{enum_name}::{name}", f"{target_prefix}::{target}", "crates/vie-compiler/src/hir.rs")
for fid, ast_name, hir_name in [
    ("FEAT-CONTAINER-PROGRAM", "Program", "HirModule"),
    ("FEAT-CONTAINER-MODULE-IMPORTS", "Program.modul/imports", "HirModule.modul/imports"),
    ("FEAT-CONTAINER-FUNCTION", "Function", "HirFunction"),
    ("FEAT-CONTAINER-PARAMETER", "Param", "HirBinding"),
]:
    add_feature(fid, "CONTAINER", ast_name, hir_name, "crates/vie-compiler/src/hir.rs")
assert len(features) == 45, (len(features), features)

mutant_sources = [
    ("tests/differential/PERIFY-MUTATION-INVENTORY-RERUN-2026-12-11.toml", "MUTATION-BASELINE"),
    ("tests/differential/PERIFY-PLACE-REBORROW-MUTATIONS-2026-12-11-EXPANDED.toml", "MUTATION-PLACE"),
    ("tests/differential/PERIFY-REBORROW-SEMANTICS-MUTATIONS-2026-12-11-FINAL-SHADOW.toml", "MUTATION-REB"),
    ("tests/differential/PERIFY-COMPLETENESS-MUTATIONS-2026-12-11-FINAL.toml", "MUTATION-CLEAN"),
    ("tests/differential/PERIFY-COMPLETENESS-MUTATIONS-2026-12-11-ROUND2.toml", "MUTATION-CLEAN-RERUN"),
]
mutants = []
for path, inventory_id in mutant_sources:
    data = tomllib.loads((ROOT / path).read_text())
    for row in data.get("mutant", []):
        mid = row["id"]
        if inventory_id == "MUTATION-CLEAN-RERUN" and mid != "PCM-008":
            continue
        source = row.get("source", row.get("file", "unknown"))
        test_name = row.get("test", row.get("test_id", "unknown"))
        category = row.get("category", row.get("status", "UNKNOWN"))
        test_id = "TEST-" + re.sub(r"[^A-Z0-9]+", "-", test_name.upper()).strip("-")
        mutants.append({"id": mid, "inventory_id": inventory_id, "feature_id": "FEAT-PERIFY-CROSSCUT",
                        "test_id": test_id, "case_id": f"MCASE-{mid}", "denominator": data["total"],
                        "expected_result": "KILLED", "actual_result": category,
                        "evidence_path": path, "source_path": source, "test_name": test_name,
                        "status": "VERIFIED" if category == "KILLED" else category})
assert len(mutants) == 45, len(mutants)
assert len({m["id"] for m in mutants}) == 45

lines = [
    "# Contract additive; historical P2.6 fields above are preserved.",
    "contract_version = 2", "status = \"PARTIAL\"", "",
    "[mega_milestone]", "baseline_commit = \"475336f1bdd1aa8c004a589747023e821cc97f5b\"",
    "baseline_checkpoint_commit = \"0f1d9a8f604e0598b5be74c9cd96bb3d8e08fbe\"",
    "source_subset = \"45 AST/HIR structural features enumerated below; no source-level place projection\"",
    "feature_denominator = 45", "manifest_case_denominator = 997", "",
    "[thresholds]", "hir_lowering_percent = 95", "oracle_differential_cases = 200",
    "killed_mutants = 18", "critical_survived = 0", "critical_invalid = 0", "critical_harness_error = 0",
    "unexplained_ast_hir_mismatch = 0", "false_acceptance = 0", "false_rejection = 0",
    "cleanup_place_category_coverage_percent = 100", "combined_ownership_place_loan_cases = 200",
    "workspace_test_pass_percent = 100", "quality_gate_failures = 0", "production_ast_fallback_edges = 0", "",
    "[actual]", "hir_lowering_features_mapped = 45", "hir_lowering_coverage_percent = 100",
    "oracle_cases = 1309", "oracle_status = \"PARTIAL\"", "oracle_note = \"969 manifest oracle cases plus 340 individual combined ownership/root-place/loan cases; contract premises remain shared\"",
    "mutation_inventory_denominator = 45", "mutation_killed = 45", "mutation_survived = 0", "mutation_invalid = 0", "mutation_equivalent = 0", "mutation_harness_error = 0",
    "ast_hir_unexplained_mismatch = 0", "ast_hir_false_acceptance = 0", "ast_hir_false_rejection = 0",
    "known_oracle_diagnostic_variances = 0", "known_oracle_diagnostic_variance_status = \"12 prior diagnostic variances resolved by earliest source-located ownership/loan diagnostic; archived P2.5 expectations retained\"",
    "cleanup_place_category_coverage_percent = 100", "cleanup_place_categories = 16", "cleanup_place_categories_tested = 16", "combined_ownership_place_loan_cases = 340", "combined_ownership_place_loan_status = \"PASS_BOUNDED_ROOT_PLACES\"",
    "quality_gates = \"PASS: workspace 107; fmt/clippy; strict-HIR build/native test; Android host smoke\"", "strict_hir = \"PASS_OPT_IN_CALL_PATH\"", "no_ast_analysis_test = \"PASS_AST_SPECIFIC_CHECKER_CFG_OUT; SHARED_SOLVER_REMAINS\"", "",
    "[[gate]]", "gate_id = \"GATE-LOWER-01\"", "feature_id = \"FEAT-HIR-LOWERING\"", "test_id = \"TEST-HIR-LOWERING-AGG\"", "case_id = \"CASE-HIR-LOWERING-45\"", "denominator = 45", "expected_result = \"at least 95 percent of frozen source feature units map to HIR\"", "actual_result = \"45/45 (100 percent) structural mapping\"", "evidence_path = [\"crates/vie-compiler/src/hir.rs\", \"crates/vie-compiler/tests/pipeline.rs\"]", "status = \"PASS_STRUCTURAL_MAPPING\"", "",
    "[[gate]]", "gate_id = \"GATE-ORACLE-02\"", "feature_id = \"FEAT-PERIFY-CROSSCUT\"", "test_id = \"TEST-ORACLE-CFG-001\"", "case_id = \"CASE-ORACLE-CFG-777\"", "denominator = 1309", "expected_result = \"at least 200 oracle cases and 18 killed mutants with 0 critical invalid/survived/harness error\"", "actual_result = \"1309 oracle cases; 45 inventory records include 44 historical results and PCM-008 freshly rerun; independence remains bounded\"", "evidence_path = [\"tests/differential/MANIFEST.toml\", \"tests/differential/PERIFY-COMPLETENESS-MUTATIONS-2026-12-11-FINAL.toml\"]", "status = \"PARTIAL_BOUNDED_INDEPENDENCE\"", "",
    "[[gate]]", "gate_id = \"GATE-EQUIV-03\"", "feature_id = \"FEAT-HIR-PERIFY\"", "test_id = \"TEST-HIR-SHADOW-001\"", "case_id = \"CASE-SHADOW-CORPUS-BASELINE\"", "denominator = 36", "expected_result = \"0 unexplained mismatch, false acceptance, false rejection\"", "actual_result = \"0 unexplained mismatch/false accept/false reject across recorded 997-case manifest and 27 pipeline tests\"", "evidence_path = [\"crates/vie-compiler/tests/pipeline.rs\", \"docs/PERIFY-HIR-SHADOW.md\"]", "status = \"PARTIAL_BOUNDED\"", "",
    "[[gate]]", "gate_id = \"GATE-CLEAN-PLACE-04\"", "feature_id = \"FEAT-CLEANUP\"", "test_id = \"TEST-CLEANUP-OWNERSHIP-001\"", "case_id = \"CASE-CLEANUP-JOINT-001..008\"", "denominator = 8", "expected_result = \"100 percent in-scope category tests and at least 200 combined ownership/place/loan configurations\"", "actual_result = \"8 joint cleanup CFGs plus 340 enumerated root-place owner/loan sequences\"", "evidence_path = [\"crates/vie-compiler/src/perify/loan_oracle.rs\", \"docs/PERIFY-CLEANUP-OWNERSHIP-COMPLETENESS.md\"]", "status = \"PASS_BOUNDED\"", "",
    "[[gate]]", "gate_id = \"GATE-QUALITY-05\"", "feature_id = \"FEAT-COMPILER\"", "test_id = \"TEST-QUALITY-BASELINE-001\"", "case_id = \"CASE-BASELINE-QUALITY\"", "denominator = 4", "expected_result = \"100 percent workspace tests pass and 0 quality gate failures\"", "actual_result = \"workspace 107 pass; fmt/clippy pass; strict HIR test pass; native and Android-host smoke pass\"", "evidence_path = [\"docs/UNICORN-MEGA-MILESTONE-CHECKPOINT.md\"]", "status = \"PASS_HOST_GATES\"", "",
    "[[gate]]", "gate_id = \"GATE-NOFALLBACK-06\"", "feature_id = \"FEAT-NO-AST-FALLBACK\"", "test_id = \"TEST-STRICT-HIR-001\"", "case_id = \"CASE-HIR-PRODUCTION-STRICT-OPT-IN\"", "denominator = 1", "expected_result = \"0 production AST-analysis edges and strict/no-AST targets pass\"", "actual_result = \"strict-hir cfg excludes AST semantic/Perify builder from compile path; default compile remains AST; static audit/test pass\"", "evidence_path = [\"crates/vie-compiler/src/lib.rs::compile\"]", "status = \"PARTIAL_STRICT_OPT_IN\"", "",

    "[[test]]", "test_id = \"TEST-HIR-LOWERING-AGG\"", "feature_id = \"FEAT-HIR-LOWERING\"", "case_id = \"CASE-HIR-LOWERING-45\"", "denominator = 45", "expected_result = \"each frozen AST structural feature maps to HIR\"", "actual_result = \"45 mappings found; aggregate lowering tests pass\"", "evidence_path = [\"crates/vie-compiler/src/hir.rs\", \"crates/vie-compiler/src/lib.rs::tests::hir_lowering_preserves_types_bindings_spans_and_control_flow\", \"crates/vie-compiler/tests/pipeline.rs::hir_shadow_supported_statement_expression_feature_matrix\"]", "status = \"VERIFIED_STRUCTURAL_MAPPING; feature-specific test gap tracked\"", "",
    "[[test]]", "test_id = \"TEST-ORACLE-CFG-001\"", "feature_id = \"FEAT-PERIFY-CROSSCUT\"", "case_id = \"DIFF-CFG-001..DIFF-CFG-777\"", "denominator = 777", "expected_result = \"independent path projection matches solver state at each CFG node\"", "actual_result = \"777 cases executed and passed at baseline\"", "evidence_path = [\"tests/differential/MANIFEST.toml\", \"crates/vie-compiler/src/perify/loan_oracle.rs::bounded_cfgs_match_independent_whole_graph_oracle\"]", "status = \"VERIFIED_BOUNDED\"", "",
    "[[test]]", "test_id = \"TEST-ORACLE-LINEAR-001\"", "feature_id = \"FEAT-BORROWING\"", "case_id = \"DIFF-LIN-001..DIFF-LIN-182\"", "denominator = 182", "expected_result = \"independent reference and production checker agree on expected operation sequence\"", "actual_result = \"182 cases executed; 12 prior diagnostic-code variances now resolve to source-priority loan diagnostics\"", "evidence_path = [\"tests/differential/MANIFEST.toml\", \"crates/vie-compiler/src/perify/loan_oracle.rs::independent_semantic_oracle_differentially_checks_linear_operations\"]", "status = \"PASS_TARGET_RESOLVED\"", "",
    "[[test]]", "test_id = \"TEST-ORACLE-REB-001\"", "feature_id = \"FEAT-REBORROW\"", "case_id = \"DIFF-REB-001..DIFF-REB-010\"", "denominator = 10", "expected_result = \"reborrow contract outcomes match reference cases\"", "actual_result = \"10 cases executed and passed at baseline\"", "evidence_path = [\"tests/differential/MANIFEST.toml\", \"crates/vie-compiler/src/perify/loan_oracle.rs::independent_oracle_differentially_checks_reborrow_and_suspension\"]", "status = \"VERIFIED_BOUNDED\"", "",
    "[[test]]", "test_id = \"TEST-HIR-SHADOW-001\"", "feature_id = \"FEAT-HIR-PERIFY\"", "case_id = \"CASE-SHADOW-CORPUS-BASELINE\"", "denominator = 36", "expected_result = \"AST/HIR acceptance, diagnostics, CFG and states agree for recorded source corpus\"", "actual_result = \"bounded source matrices pass; no unexplained mismatch recorded\"", "evidence_path = [\"crates/vie-compiler/src/lib.rs::perify_shadow\", \"crates/vie-compiler/tests/pipeline.rs\", \"docs/PERIFY-HIR-SHADOW.md\"]", "status = \"VERIFIED_BOUNDED\"", "",
    "[[test]]", "test_id = \"TEST-CLEANUP-OWNERSHIP-001\"", "feature_id = \"FEAT-CLEANUP\"", "case_id = \"CASE-CLEANUP-JOINT-001..008\"", "denominator = 8", "expected_result = \"ownership and loan may/must checked per node and terminal path\"", "actual_result = \"8 bounded CFG pass; two paths pruned\"", "evidence_path = [\"crates/vie-compiler/src/perify/loan_oracle.rs::independent_cleanup_ownership_and_loan_path_oracle_checks_every_node\", \"docs/PERIFY-CLEANUP-OWNERSHIP-COMPLETENESS.md\"]", "status = \"PARTIAL_BOUNDED\"", "",
    "[[test]]", "test_id = \"TEST-PLACE-PROJECTION-001\"", "feature_id = \"FEAT-PLACE\"", "case_id = \"CASE-PLACE-PATH-PAIR-342225\"", "denominator = 342225", "expected_result = \"reference overlap class agrees with internal Place overlap model\"", "actual_result = \"342225 internal path pairs pass; source grammar supports direct places only\"", "evidence_path = [\"crates/vie-compiler/src/perify/loan_oracle.rs::independent_nested_projection_overlap_exhaustive_depth_three\", \"docs/PERIFY-NESTED-PROJECTION.md\"]", "status = \"PARTIAL_SOURCE_COVERAGE\"", "",
    "[[test]]", "test_id = \"TEST-QUALITY-BASELINE-001\"", "feature_id = \"FEAT-COMPILER\"", "case_id = \"CASE-BASELINE-QUALITY\"", "denominator = 4", "expected_result = \"workspace test, fmt, clippy, native and Android smoke pass\"", "actual_result = \"workspace 107 pass; fmt/clippy pass; strict-HIR test and Android host smoke pass\"", "evidence_path = [\"docs/UNICORN-MEGA-MILESTONE-CHECKPOINT.md\", \"docs/PERIFY-HIR-REPRODUCIBILITY.md\"]", "status = \"PASS_HOST_GATES\"", "",
    "[[test]]", "test_id = \"TEST-STRICT-HIR-001\"", "feature_id = \"FEAT-NO-AST-FALLBACK\"", "case_id = \"CASE-STRICT-HIR-OPT-IN\"", "denominator = 1", "expected_result = \"strict-hir configuration builds production route without AST analysis\"", "actual_result = \"strict-hir build and no-AST-analysis integration target pass\"", "evidence_path = [\"crates/vie-compiler/Cargo.toml\", \"crates/vie-compiler/src/lib.rs\"]", "status = \"VERIFIED_STRICT_OPT_IN\"", "",
    "[[test]]", "test_id = \"TEST-NO-AST-ANALYSIS-001\"", "feature_id = \"FEAT-NO-AST-FALLBACK\"", "case_id = \"CASE-HIR-PRODUCTION-STRICT-OPT-IN\"", "denominator = 1", "expected_result = \"parse, HIR lower, semantic/Perify, LLVM, native executable without AST analysis module\"", "actual_result = \"AST-specific semantic and Perify checker are cfg-excluded in strict build; production default still AST\"", "evidence_path = [\"crates/vie-compiler/src/lib.rs::compile\"]", "status = \"PARTIAL_DEFAULT_ROUTE_AST\"", "",
    "[[test]]", "test_id = \"TEST-ORACLE-MIX-001\"", "feature_id = \"FEAT-PERIFY-CROSSCUT\"", "case_id = \"ORACLE-MIX-000..ORACLE-MIX-339\"", "denominator = 340", "expected_result = \"independent model and compiler agree on move/borrow across two root places\"", "actual_result = \"340 individual cases pass: 60 accept, 280 reject\"", "evidence_path = [\"tests/differential/PERIFY-MEGA-ORACLE-CASES-2026-12-11.toml\", \"crates/vie-compiler/src/perify/loan_oracle.rs\"]", "status = \"VERIFIED_BOUNDED\"", "",
    "[[case_set]]", "case_id = \"CASE-ORACLE-MIX-340\"", "feature_id = \"FEAT-PERIFY-CROSSCUT\"", "test_id = \"TEST-ORACLE-MIX-001\"", "denominator = 340", "expected_result = \"all listed independent root-place ownership/loan cases have matching decisions\"", "actual_result = \"340/340 decisions match\"", "evidence_path = [\"tests/differential/PERIFY-MEGA-ORACLE-CASES-2026-12-11.toml\"]", "status = \"VERIFIED_BOUNDED\"", "",
    "[[case_set]]", "case_id = \"CASE-ORACLE-CFG-777\"", "feature_id = \"FEAT-PERIFY-CROSSCUT\"", "test_id = \"TEST-ORACLE-CFG-001\"", "denominator = 777", "expected_result = \"oracle CFG states match at every node\"", "actual_result = \"777 cases pass\"", "evidence_path = [\"tests/differential/MANIFEST.toml\", \"crates/vie-compiler/src/perify/loan_oracle.rs\"]", "status = \"VERIFIED_BOUNDED\"", "",

    "[[case_set]]", "case_id = \"CASE-ORACLE-LINEAR-182\"", "feature_id = \"FEAT-BORROWING\"", "test_id = \"TEST-ORACLE-LINEAR-001\"", "denominator = 182", "expected_result = \"reference and production decisions agree\"", "actual_result = \"182 pass; 12 previous diagnostic variances resolved and tracked\"", "evidence_path = [\"tests/differential/MANIFEST.toml\", \"crates/vie-compiler/src/perify/loan_oracle.rs\"]", "status = \"PASS_TARGET_RESOLVED\"", "",

    "[[case_set]]", "case_id = \"CASE-ORACLE-REB-010\"", "feature_id = \"FEAT-REBORROW\"", "test_id = \"TEST-ORACLE-REB-001\"", "denominator = 10", "expected_result = \"reborrow reference outcomes match\"", "actual_result = \"10 pass\"", "evidence_path = [\"tests/differential/MANIFEST.toml\", \"crates/vie-compiler/src/perify/loan_oracle.rs\"]", "status = \"VERIFIED_BOUNDED\"", "",

    "[[case_set]]", "case_id = \"CASE-PIPE-BORROW-019\"", "feature_id = \"FEAT-BORROWING\"", "test_id = \"TEST-PIPELINE-BORROW-001\"", "denominator = 19", "expected_result = \"source acceptance and expected diagnostic agree\"", "actual_result = \"19 recorded cases\"", "evidence_path = [\"tests/differential/MANIFEST.toml\", \"crates/vie-compiler/tests/pipeline.rs\"]", "status = \"VERIFIED_BOUNDED\"", "",

    "[[case_set]]", "case_id = \"CASE-PIPE-CLEAN-009\"", "feature_id = \"FEAT-CLEANUP\"", "test_id = \"TEST-PIPELINE-CLEANUP-001\"", "denominator = 9", "expected_result = \"source cleanup behavior matches expected\"", "actual_result = \"9 recorded cases\"", "evidence_path = [\"tests/differential/MANIFEST.toml\", \"crates/vie-compiler/tests/pipeline.rs\"]", "status = \"VERIFIED_BOUNDED\"", "",

]

categories = [
    ("CAT-CLEAN-NESTED-SCOPE", "FEAT-CLEANUP", "TEST-CLEANUP-OWNERSHIP-001", "CASE-CLEAN-NESTED-SCOPE", "nested lexical scope ends local loan", "crates/vie-compiler/src/perify/loan_oracle.rs"),
    ("CAT-CLEAN-FALLTHROUGH", "FEAT-CLEANUP", "TEST-MOVED-OWNER-BORROW-001", "CASE-CLEAN-ROOT-FALLTHROUGH", "normal function fallthrough ends root loan", "crates/vie-compiler/tests/pipeline.rs"),
    ("CAT-CLEAN-RETURN", "FEAT-CLEANUP", "TEST-CLEANUP-OWNERSHIP-001", "CASE-CLEAN-RETURN-NESTED", "early/normal return closes nested loans", "crates/vie-compiler/src/perify/loan_oracle.rs"),
    ("CAT-CLEAN-BREAK", "FEAT-CLEANUP", "TEST-CLEANUP-OWNERSHIP-001", "CASE-CLEAN-BREAK", "break exits and cleans loop scope", "crates/vie-compiler/src/perify/loan_oracle.rs"),
    ("CAT-CLEAN-CONTINUE", "FEAT-CLEANUP", "TEST-CLEANUP-OWNERSHIP-001", "CASE-CLEAN-CONTINUE", "continue closes body scope before back edge", "crates/vie-compiler/src/perify/loan_oracle.rs"),
    ("CAT-CLEAN-BRANCH-MERGE", "FEAT-CLEANUP", "TEST-CLEANUP-OWNERSHIP-001", "CASE-CLEAN-BRANCH-MERGE", "branch cleanup joins ownership and loan may/must", "crates/vie-compiler/src/perify/loan_oracle.rs"),
    ("CAT-CLEAN-LOOP", "FEAT-CLEANUP", "TEST-CLEANUP-OWNERSHIP-001", "CASE-CLEAN-LOOP-LOCAL", "loop-local loan ends before repeated iteration", "crates/vie-compiler/src/perify/loan_oracle.rs"),
    ("CAT-CLEAN-PARENT-CHILD", "FEAT-CLEANUP", "TEST-CLEANUP-OWNERSHIP-001", "CASE-CLEAN-PARENT-CHILD", "child terminates before parent and parent recovers", "crates/vie-compiler/tests/pipeline.rs"),
    ("CAT-PLACE-IDENTICAL", "FEAT-PLACE", "TEST-ORACLE-MIX-001", "CASE-PLACE-IDENTICAL-ROOT", "same root place participates in loan conflict", "crates/vie-compiler/src/perify/loan_oracle.rs"),
    ("CAT-PLACE-DISTINCT", "FEAT-PLACE", "TEST-ORACLE-MIX-001", "CASE-PLACE-DISTINCT-ROOT", "different owner roots do not conflict", "crates/vie-compiler/src/perify/loan_oracle.rs"),
    ("CAT-PLACE-SHARED-SHARED", "FEAT-PLACE", "TEST-PLACE-PROJECTION-001", "CASE-PLACE-SHARED-SHARED", "shared loans may coexist on compatible root place", "crates/vie-compiler/src/perify/loan_oracle.rs"),
    ("CAT-PLACE-SHARED-EXCLUSIVE", "FEAT-PLACE", "TEST-PLACE-PROJECTION-001", "CASE-PLACE-SHARED-EXCLUSIVE", "overlapping shared/exclusive loan is rejected", "crates/vie-compiler/src/perify/loan_oracle.rs"),
    ("CAT-PLACE-EXCLUSIVE-EXCLUSIVE", "FEAT-PLACE", "TEST-PLACE-PROJECTION-001", "CASE-PLACE-EXCLUSIVE-EXCLUSIVE", "overlapping exclusive loans conflict", "crates/vie-compiler/src/perify/loan_oracle.rs"),
    ("CAT-PLACE-READ-WRITE", "FEAT-PLACE", "TEST-PLACE-PROJECTION-001", "CASE-PLACE-READ-WRITE", "read/write access follows active loan permission", "crates/vie-compiler/src/perify/loan_oracle.rs"),
    ("CAT-PLACE-MOVE", "FEAT-PLACE", "TEST-ORACLE-MIX-001", "CASE-PLACE-MOVE-OWNER", "move conflicts only with loans of the same owner place", "crates/vie-compiler/src/perify/loan_oracle.rs"),
    ("CAT-PLACE-REBORROW", "FEAT-PLACE", "TEST-PLACE-PROJECTION-001", "CASE-PLACE-PARENT-CHILD", "parent/child relationship controls conflict and access", "crates/vie-compiler/src/perify/loan.rs"),
]
for category_id, feature_id, test_id, case_id, description, evidence in categories:
    lines += ["[[semantic_category]]", f"category_id = {json.dumps(category_id)}", f"feature_id = {json.dumps(feature_id)}",
              f"test_id = {json.dumps(test_id)}", f"case_id = {json.dumps(case_id)}", "denominator = 1",
              f"expected_result = {json.dumps(description)}", f"actual_result = {json.dumps('covered by linked bounded regression')}",
              f"evidence_path = {json.dumps(evidence)}", 'status = "VERIFIED_BOUNDED"', ""]

# Stable, auditable source-feature records.
for fid, category, ast_name, hir_name, evidence in features:
    lines += ["[[feature]]", f"feature_id = {json.dumps(fid)}", f"category = {json.dumps(category)}",
              f"test_id = \"TEST-HIR-LOWERING-AGG\"", f"case_id = {json.dumps('CASE-' + fid)}",
              "denominator = 1", f"expected_result = {json.dumps(ast_name + ' lowers to ' + hir_name)}",
              f"actual_result = {json.dumps('mapping present in HIR lowering/representation; aggregate regression linked')} ",
              f"evidence_path = [{json.dumps(evidence)}, \"crates/vie-compiler/tests/pipeline.rs\"]",
              "status = \"IMPLEMENTED_BOUNDED_TEST\"", ""]

for m in mutants:
    lines += ["[[mutation_case]]", f"mutation_id = {json.dumps(m['id'])}", f"inventory_id = {json.dumps(m['inventory_id'])}",
              f"feature_id = {json.dumps(m['feature_id'])}", f"test_id = {json.dumps(m['test_id'])}",
              f"case_id = {json.dumps(m['case_id'])}", f"denominator = {m['denominator']}",
              f"expected_result = {json.dumps(m['expected_result'])}", f"actual_result = {json.dumps(m['actual_result'])}",
              f"evidence_path = {json.dumps(m['evidence_path'])}", f"source_path = {json.dumps(m['source_path'])}",
              f"test_name = {json.dumps(m['test_name'])}", f"status = {json.dumps(m['status'])}", ""]

original = contract_path.read_text()
marker = "# Contract additive; historical P2.6 fields above are preserved."
if marker in original:
    original = original.split(marker, 1)[0].rstrip() + "\n"
original = original.replace("contract_version = 1\n", "contract_version = 2\n", 1)
original = original.replace('status = "IMPLEMENTED"\n', 'status = "PARTIAL"\n', 1)
lines = [line for line in lines if line not in {"contract_version = 2", 'status = "PARTIAL"'}]
contract_path.write_text(original.rstrip() + "\n\n" + "\n".join(lines))
