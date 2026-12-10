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
# PASS: 111 tests (63 compiler unit, 27 pipeline, 4 build, 2 runtime, 1 stdlib, 11 syntax, 3 CLI)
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

Final mutation rerun (after native temp-basename fix): four inventories were run in separate disposable workspaces: baseline 18/18, place 10/10, reborrow 9/9, cleanup 8/8. Aggregate: 45 KILLED, 0 SURVIVED, 0 INVALID, 0 EQUIVALENT, 0 HARNESS_ERROR.

Two native builds of `contoh/halo.un` on the same host/toolchain were byte-identical after stabilizing the temporary LLVM input basename. SHA-256 for the reproduced pair: `13aae4bc57e01acf9ea44336a17adc0f58e518d2bc5bcc535a050714105fbd1b`. The CLI regression repeats this check. This is same-host evidence, not a cross-host reproducibility claim.
- Implementation checkpoint commit: `98b87188918cae854bb96b42dc3303ecdea76402`; working tree was clean after commit.

## Final rerun 2 — 2026-12-11

Catatan di atas merekam pengujian pada checkpoint sebelumnya (111/106 test dan inventori mutation parsial); bagian tersebut dipertahankan sebagai sejarah. Rerun paling baru pada source sebelum commit dokumentasi ini menghasilkan:

- Host: Termux/Android, `aarch64-linux-android`; Rust/Cargo 1.99.1, LLVM 21.1.8, Clang target `aarch64-unknown-linux-android24`.
- `cargo test --workspace`: 112 lulus.
- `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets`, dan `cargo clippy --workspace --all-targets --no-default-features --features strict-hir`: lulus.
- `cargo test --workspace --no-default-features --features strict-hir`: 44 lulus; termasuk 3 test `hir_production_no_ast`, sementara test AST comparator dikecualikan oleh konfigurasi strict.
- `python3 tests/differential/run_mega_oracle_cases.py`: 340 hasil individual disimpan.
- `validate.py`, `validate_contract.py`, `validate_mega_contract.py`, dan `audit_strict_hir.py`: lulus. Kontrak memvalidasi 45 fitur, 997 case stabil, 45 mutant individual, dan enam gate.
- Empat mutation runner pada workspace sementara: MUT 18/18, PRM 10/10, RSM 9/9, PCM 8/8 KILLED; total 45 KILLED, 0 SURVIVED, 0 INVALID, 0 EQUIVALENT, 0 HARNESS_ERROR. Artefak terbaru menggunakan suffix `FINAL-RERUN-2`; hasil sebelumnya `FINAL-CURRENT` tidak ditimpa.
- Dua output native `contoh/halo.un` pada host/toolchain yang sama identik byte, SHA-256 `13aae4bc57e01acf9ea44336a17adc0f58e518d2bc5bcc535a050714105fbd1b`.
- `vie doctor` melaporkan target host Android AArch64 dan strict-HIR menjalankan contoh native. Ini bukan cross-target build.

Git provenance terkini: baseline `475336f1bdd1aa8c004a589747023e821cc97f5b`; checkpoint implementasi terdahulu `98b87188918cae854bb96b42dc3303ecdea76402`; perubahan rerun dan toolchain dicatat pada commit `6e4e962` (`Complete Unicorn mega milestone checkpoint`). Repo telah diinisialisasi pada pekerjaan sebelumnya; clean clone eksternal tidak dijalankan.
