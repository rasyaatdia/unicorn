# Perify diagnostic priority resolution

Tracking ID: `TRACK-PERIFY-DIAG-001`. Status: **RESOLVED**.

## Reproduction and cause

The 12 case IDs `DIFF-LIN-059..061`, `DIFF-LIN-089..091`, `DIFF-LIN-150..152`, and `DIFF-LIN-180..182` reject in both expected and actual behavior. The earlier path reported `VUE-PERIFY-001` from a later use of an owner after a move, masking an earlier loan conflict (`VUE-LOAN-014` or `VUE-LOAN-015`). `diagnostics_at_fixed_point` was always selected before `diagnostics_loans`, regardless of source location.

## Fix and verification

The analyzer now combines ownership and loan diagnostics and selects the earliest source location; cleanup leak diagnostics remain after semantic findings. The 12 current results are the target loan diagnostic, with decision parity unchanged. The P2.5 historical values remain in each manifest row as `p2_5_observed_diagnostics = ["VUE-PERIFY-001"]` and `p2_5_status = "PARTIAL"`. The active 997-case manifest now marks those rows VERIFIED. Reproduce with `cargo test -p vie-compiler --lib independent_semantic_oracle_differentially_checks_linear_operations` and `python3 tests/differential/validate.py`.
