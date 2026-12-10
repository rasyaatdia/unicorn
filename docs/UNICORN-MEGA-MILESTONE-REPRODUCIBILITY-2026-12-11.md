# Mega milestone reproducibility record — 2026-12-11

- Workspace root: `Unicorn/`; Git repository initialized during Phase 0 (not a pre-existing clean checkout).
- Baseline commit: `475336f1bdd1aa8c004a589747023e821cc97f5b`.
- Phase 0 checkpoint commit: `0f1d9a8f604e0598b5be74c9cd96bb3d8e08fbe`.
- Verification contract commit: `47aa5887d3c3dcbdb25f6c30ac7d914a8505f1e6`.
- Host: Android 12/Termux, `aarch64-linux-android`; kernel `5.10.246-android12`.
- `rustc 1.99.1 (58cf8f9c3 2026-10-13)`, `cargo 1.99.1`; `llvm-config 21.1.8`; Clang target `aarch64-unknown-linux-android24`.
- Rust/Cargo/LLVM versions and host target triple above are machine-local; no cross-target Android build is claimed.
- Source tree before phase implementation was recorded in baseline commit; no clean checkout from external upstream is claimed.

Commands and final results on this workspace:

```sh
cargo test --workspace
# PASS: 107 tests (63 compiler unit, 27 pipeline, 4 build, 2 runtime, 1 stdlib, 10 syntax)
cargo fmt --all -- --check
# PASS
cargo clippy --workspace --all-targets
# PASS
cargo check -p vie-compiler --no-default-features --features strict-hir
# PASS
cargo test -p vie-compiler --no-default-features --features strict-hir --test hir_production_no_ast
# PASS: 3 strict-HIR tests (native executable, moved-owner rejection, entry-point validation)
python3 tests/differential/validate.py
python3 tests/differential/validate_contract.py
python3 tests/differential/validate_mega_contract.py
python3 tests/differential/run_mega_oracle_cases.py
python3 tests/differential/audit_strict_hir.py
# PASS; individual oracle and mutant outcomes are stored as TOML artifacts
cargo test -p vie-compiler --test pipeline borrowing_an_owner_after_move_is_rejected_in_ast_and_hir
# PASS
cargo run -q -p vie -- doctor
cargo run -q -p vie --no-default-features --features strict-hir -- run contoh/halo.un
# PASS on Android AArch64 host; output: "Halo dari Unicorn" and "16"
```

Mutation runner round two: 8/8 KILLED, 0 SURVIVED, 0 INVALID, 0 EQUIVALENT, 0 HARNESS_ERROR. This reruns cleanup mutant IDs PCM-001..008 only; 44 preceding inventory entries preserve historical evidence and are not represented as a full rerun against final source.
- Implementation checkpoint commit: `98b87188918cae854bb96b42dc3303ecdea76402`; working tree was clean after commit.
