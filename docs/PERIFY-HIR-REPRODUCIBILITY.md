# Perify HIR reproducibility record

Date: 2026-12-10. This record describes the current workspace, not a clean checkout.

## Environment

- Rust: `rustc 1.99.1 (58cf8f9c3 2026-10-13)` (source tarball build).
- Cargo: `cargo 1.99.1 (5f94df478 2026-08-27)`.
- Host: Linux Android 12 kernel, `aarch64` (Termux); `uname -a`: `Linux localhost 5.10.246-android12-9-00021-gc9ff65e4f0d7-ab15866348 #1 SMP PREEMPT Tue Jul 14 17:45:19 UTC 2026 aarch64 Android`.
- Git: repository metadata unavailable (`git rev-parse --is-inside-work-tree` failed); no commit ID, clean-tree status, or clean-checkout claim is possible.

## Commands and observed results

- `cargo test --workspace` — PASS, 94 tests: compiler unit 56, pipeline 21, build 4, runtime 2, stdlib 1, syntax 10; 0 failures.
- `cargo fmt --all -- --check` — PASS.
- `cargo clippy --workspace --all-targets` — PASS, no diagnostics.
- `python3 tests/differential/hir_multi_binding_mutation_suite.py` — completed 9 HMM mutations; its output and original results file only preserve abbreviated evidence. See dated reconciliation runner/result for assertion-level classification.
- `python3 tests/differential/hir_multi_binding_mutation_reconciliation.py` — new dated per-mutant reconciliation; use this command to reproduce detailed results.
- `cargo run -q -p vie -- run contoh/halo.un` — PASS on native Android AArch64 host; output `Halo dari Unicorn` and `16`.
- Native borrow regressions ran as part of workspace pipeline tests (21/21 pass). No separate Android cross-target build was run.

## Reproduction from a clean source tree

A fresh checkout cannot be verified from this environment because `.git` metadata is unavailable. On a source tree containing this workspace and dependencies, run the commands above from `Unicorn/`. The mutation runners copy the workspace to a temporary directory and build each mutant there; they rely on Cargo dependencies/cache being available. Do not infer a clean-checkout result from this in-place workspace run.

## Artifact fingerprints

SHA-256 at review time (before adding this review's documents; source inputs were not changed):

- `docs/PERIFY-MULTI-BINDING-CHECKPOINT.md`: `f85f2cee7b0685f9d6a6a9acf0b96eb228b5c501e288c285426b9793a3d5fc98`
- `crates/vie-compiler/src/perify/loan_oracle.rs`: `3804879cb9c7634f8ffa29d09f9e0ca5d53312d7c1430a5ba5d0b1ef220705a8`
- `crates/vie-compiler/tests/pipeline.rs`: `ca354d27e649d66ea30624d5a913e37b42745d0bd373973dfa5bc631ab92583f`
- `tests/differential/hir_multi_binding_mutation_suite.py`: `d9b1665bb2686e8e6f9902c775487099b090d8ef75cc75ef1650e0eff5aefdb0`

No historical checkpoint archive/hash was available to independently verify in this workspace. These are fingerprints of listed files only, not a complete source artifact hash.

## Mega-milestone rerun (2026-12-11)

- `rustc --version --verbose`: rustc 1.99.1 (58cf8f9c3, 2026-10-13), host `aarch64-linux-android`, LLVM 21.1.8. Cargo 1.99.1 (5f94df478, 2026-08-27).
- `cargo test --workspace`: PASS, 106 (63 compiler unit, 26 pipeline, 4 build, 2 runtime, 1 stdlib, 10 syntax).
- `cargo fmt --all -- --check`: PASS.
- `cargo clippy --workspace --all-targets`: PASS.
- Native borrow regressions: PASS (`borrow_surface_compiles_and_runs_natively`, `shared_loans_coexist_and_exclusive_reborrow_restores_parent`).
- Android AArch64 host smoke: `cargo run -q -p vie -- run contoh/halo.un` PASS; output `Halo dari Unicorn`, `16`. This is execution on native Android AArch64, not a cross-target build.
- Mega cleanup/projection mutation runner: 7/7 KILLED, individual TOML artifact hash `92f0082700039d9978f522e293d243658d8dfade2911da71f453f4e50f8d1579`.
- Git metadata remains unavailable. No clean checkout, commit hash, or clean-worktree claim is made. Mutation runners build temporary workspace copies but do not establish a clean Git checkout. Reproduce from workspace root with commands above and `python3 tests/differential/perify_completeness_mutation_suite.py`.

## Mega milestone native artifact check — 2026-12-11

Two separate `vie build` invocations for `contoh/halo.un` on the same Android AArch64 Termux host/toolchain produced byte-identical executables after the compiler began using a stable LLVM input basename inside unique temporary directories. SHA-256: `13aae4bc57e01acf9ea44336a17adc0f58e518d2bc5bcc535a050714105fbd1b`. A CLI regression reruns the check. This does not establish cross-machine reproducibility; NDK/Clang versions and host remain part of the build inputs.

## Rerun mega-milestone terbaru — 2026-12-11

Catatan awal di atas merekam keadaan sebelum Git metadata tersedia. Repository kemudian diinisialisasi pada fase baseline; ini tidak mengubah catatan historis. Rerun terbaru: workspace 112 test lulus; strict-HIR workspace 44 test lulus; fmt, Clippy kedua konfigurasi, 340 case oracle, validator manifest/kontrak, audit strict-HIR, dan inventori mutation 45/45 terpilih lulus. Mutation individual berada pada empat artefak `*-FINAL-RERUN-2.toml`. Host adalah Termux Android AArch64 dengan Rust/Cargo 1.99.1 dan LLVM 21.1.8. Tidak ada clean clone eksternal atau cross-target Android build yang diklaim. Lihat `UNICORN-MEGA-MILESTONE-REPRODUCIBILITY-2026-12-11.md` untuk command lengkap dan batas bukti.
