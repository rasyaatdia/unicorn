# Perify P2.5/P2.6 mutation inventory audit

Date: 2026-12-11. Status: **PASS for the 18 recorded mutants rerun on this workspace**. Historical archives remain unchanged.

## Scope and provenance

The available generator is `tests/differential/mutation_suite.py` with 18 manual mutation definitions. Historical rows are in `MUTATION_RESULTS.toml` (P2.5) and `P2.6_MUTATION_RERUN.toml` (P2.6). Both archives recorded 18 KILLED. No Git metadata or discard ledger is available, so this is the complete recorded inventory, not a provable lifetime inventory.

The new runner `tests/differential/perify_mutation_inventory_audit.py` reruns the same anchors and targeted commands in a temporary workspace copy and writes a new result file. It does not write either historical archive. Each new row records mutant ID, source, rule, test, exact command, exit status, P2.5/P2.6 historical status, assertion/panic excerpt, full outcome category, and bounded output tail.

Outcome handling:

- `KILLED`: the single linked test ran and reported failure with panic/assertion evidence.
- `SURVIVED`: the single linked test passed under mutation.
- `INVALID`: mutation anchor was not unique or mutant did not build.
- `EQUIVALENT`: reserved for an independently reviewed equivalent mutant; none identified.
- `HARNESS_ERROR`: target test did not run exactly once or Cargo termination could not be classified.

## New rerun result

The dated inventory `tests/differential/PERIFY-MUTATION-INVENTORY-RERUN-2026-12-11.toml` records all 18 rows individually:

| Category | Count |
|---|---:|
| KILLED | 18 |
| SURVIVED | 0 |
| INVALID | 0 |
| EQUIVALENT | 0 |
| HARNESS_ERROR | 0 |

All 18 anchors occurred exactly once; all 18 targeted tests ran once and returned exit 101 after test panic/assertion. Every result matched the recorded P2.5 and P2.6 status (`KILLED`). This verifies the available 18-row inventory against the current source and harness, not unknown pre-inventory history.

## Historical anomaly mapping

The old DIFF-CFG-001 failure is MUT-016, the deliberately disabled loop back-edge requeue. DIFF-CFG-269 is MUT-015, the deliberately wrong may-active merge. Both failures are expected mutant kills. They are not unmutated baseline failures. They remain preserved in the P2.6 historical file and are also summarized in the new per-mutant rows.

## Reproduce

From `Unicorn/`, run:

```sh
python3 tests/differential/perify_mutation_inventory_audit.py
```

The runner writes only `PERIFY-MUTATION-INVENTORY-RERUN-2026-12-11.toml`. Its temporary workspace needs the same dependencies/toolchain and enough disk space for a build. No claim of clean Git checkout can be made in this environment.

## Place/reborrow mutation extension

The new runner `tests/differential/perify_place_reborrow_mutation_suite.py` writes `PERIFY-PLACE-REBORROW-MUTATIONS-2026-12-11-EXPANDED.toml` and targets the independent place/reborrow matrix plus cleanup ownership path oracle. The inventory covers root-place filtering, tuple disjointness, field-layout proof, shared/exclusive conflict, parent-child owner link, parent suspension, child termination/recovery, invalid shared-to-exclusive reborrow, parent-end ordering, and ownership state after move/cleanup. This is a new inventory, separate from both historical P2 archives and the P2 rerun above.
