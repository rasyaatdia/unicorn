# Unicorn ecosystem checkpoint — 2026-12-11

> **Koreksi status bertanggal 2026-12-13:** Bagian di bawah adalah snapshot historis 2026-12-11. Sejak snapshot ini, compiler source Unicorn telah tersedia dan bootstrap dasar Stage 1→2→3 berhasil direproduksi; LLVM IR Stage 2/3 identik. CLI produksi `vie` dan jalur compiler normal masih Rust, Stage 1 masih dibangun oleh Rust, dan self-hosting penuh belum selesai. Lihat [`UNICORN-SELF-HOSTING-STAGE2.md`](UNICORN-SELF-HOSTING-STAGE2.md) untuk bukti terbaru.

## Status

**PARTIAL.** Working tree continues from actual Git HEAD `58104b70444040fa1d08fac4851e2eeffc0cfe0b`; changes in this checkpoint are uncommitted. Prior archives and the 3d830ef checkpoint remain intact. No language grammar changed in this slice.

## Implemented

- **VPM local registry:** added `vie-package` and the `vpm` CLI (`init`, `publish`, `resolve`, `verify`, `install`). `.vmd` metadata, numeric SemVer constraints, deterministic `vie.lock`, resolver backtracking, immutable local publication, SHA-256 tree integrity, lock validation, and cache installation are implemented. `vie-build` loads checksum-verified cached package imports; `vie build` and `vie run` use this integration.
- **VPM proof:** `contoh/vpm/` has a `salut@1.2.0` package and a dependent project. Published to a local registry, resolved and verified its lock, installed into `.vie/packages`, built, and ran to output `42`. A second resolution produced byte-identical `vie.lock`; a second native build had the same SHA-256 (`31a1ecf3189a97a638bb171e6b47a2ae67e88e2368d31c98c6a04d2236d8a43e`). Remote registry is not implemented.
- **UIS local installer:** added a separate `uis` crate and CLI with Android/Termux host detection, target compatibility checks, installation manifest, safe local install, integrity verification, upgrade, repair, and uninstall. Installation lifecycle is tested. Detection here reports Android/AArch64 (`aarch64-android`).
- **Native runtime ABI:** `vie-runtime` now builds `rlib` and `staticlib`; added allocation/free, owned UTF-8 strings, stdin line reads, file read/write, stdout/stderr, environment lookup, and path existence. The Rust unit suite has five tests covering allocator lifecycle, invalid inputs, file/UTF-8 behavior, environment values, and paths. Added status codes, C header, UTF-8 validation, explicit buffer cleanup, and stream flush. `tests/runtime/run_native_abi.sh` links and runs a C executable against the static runtime, covering input/output, file roundtrip, and free lifecycle.
- **Perify place model:** nested field projection behavior is now tested: parent/child place overlap, unknown alias conservatism, and field disjointness only with layout proof. This is model-level support only; field access has no language/AST/HIR/codegen implementation.
- **Runtime source API decision:** `docs/runtime-api.md` records the native ABI and a source-level ownership/error contract for future `vin`, `vfin`, `vfout`, and `vferr` bindings. Those language functions are not callable yet; the specification keeps EOF distinct from an empty line and requires typed I/O errors and owned text.

## Verification

- `cargo test --workspace`: **147 passed**.
- `cargo test --workspace --no-default-features --features strict-hir`: **102 passed**.
- `cargo fmt --all -- --check`: passed.
- `cargo clippy --workspace --all-targets -- -D warnings`: passed.
- `tests/runtime/run_native_abi.sh`: passed on Android/AArch64 Termux.
- VPM end-to-end local registry/project test: passed; rebuild lock and native binary identical.
- UIS CLI lifecycle (install, verify, upgrade, verify, repair, uninstall): passed. `uis detect` reports Android/AArch64.
- Existing differential validators: 997 case manifest, 45-feature mega-contract, strict-HIR path audit all passed.
- Fresh mutation rerun in a disposable workspace: **45/45 KILLED**, with no survivors, invalid mutants, equivalent mutants, or harness errors. New evidence files: `tests/differential/P2.6_MUTATION_RERUN-CURRENT-ECOSYSTEM.toml`, `tests/differential/PERIFY-PLACE-REBORROW-MUTATIONS-CURRENT-ECOSYSTEM.toml`, `tests/differential/PERIFY-REBORROW-SEMANTICS-MUTATIONS-CURRENT-ECOSYSTEM.toml`, and `tests/differential/PERIFY-COMPLETENESS-MUTATIONS-CURRENT-ECOSYSTEM.toml`. Earlier evidence files were not replaced.

## Changed paths

Workspace manifests/lockfile; `crates/vie-package/`; `crates/vie-build/` (including VPM project/cache integration regression); `toolchain/vpm/`; `toolchain/vie/`; `contoh/vpm/`; `toolchain/uis/`; `docs/UIS-LOCAL-INSTALLER.md`; `crates/vie-runtime/`; `tests/runtime/`; `docs/runtime-api.md`; `crates/vie-compiler/src/perify/place.rs`; four new mutation evidence files; this checkpoint.

## HIR status

`strict-hir` remains opt-in. The AST parser/frontend stays. No-fallback call-path audit passes for strict mode, whose path verifies HIR, runs HIR Perify/folding, and emits native code. `compile()` still uses AST semantic/Perify decisions by default; shared solver/frontend code and diagnostic/semantic parity gaps remain. HIR promotion gate is **not met**, so HIR is not promoted.

## Not implemented / known blockers

- No struct/enum/tuple/array/collection native language support. The parser, type checker, HIR and LLVM generators still lack construct/field expression paths; safe aggregate text cleanup/drop is also absent.
- No source-level `vin`, `vfin`, `vfout`, or `vferr`; `teks` ownership/drop and generic `Hasil<T, E>` are unavailable. Runtime ABI does not by itself imply language integration.
- Standard library remains narrow beyond the runtime C ABI and existing numeric intrinsic; formatting, general strings/collections, conversions, path/environment wrappers, and public typed errors are incomplete.
- VPM currently has a local directory registry and numeric `major.minor.patch` versions without prereleases. No remote protocol/server, registry authentication, or publisher signatures.
- UIS is local-only and unsigned. No remote downloader/mirror, GUI, or translated locale packs. Linux, Windows, macOS and non-Android architectures are not tested.
- Snapshot 2026-12-11 — self-hosting not started: language file/string/collection/type support was recorded as insufficient; see the status correction at the top for the later Stage 1→2→3 bootstrap proof.
- Android/AArch64 host is the only build/runtime-tested target. LLVM backend target listings do not establish ABI/runtime support elsewhere.
- The selected 45-mutant inventory is evidence for its existing semantic scope; it does not cover newly unsupported aggregate language features.

## Platform matrix

| Target | Status |
|---|---|
| Android AArch64 / Termux | Build tested, runtime tested; current host baseline |
| Linux x86-64 / x86 / AArch64 / ARMv7 / RISC-V32 / RISC-V64 | Planned; not build/runtime tested |
| Windows x86-64 / x86 / AArch64 / ARMv7 / RISC-V32 / RISC-V64 | Planned; not build/runtime tested |
| macOS x86-64 / AArch64 | Planned; not build/runtime tested |

## Next blockers

1. Complete aggregate type grammar, AST, type checking, HIR, Perify place projection, cleanup, LLVM layout/codegen, and executable tests.
2. Add owned `teks`, typed `Hasil`/I/O error, and source-level stream/file APIs through compiler/runtime.
3. Close AST/HIR semantic and diagnostic parity before changing default `compile()`.
4. Expand runtime/stdlib and VPM/UIS verification/security protocols.
5. Implement a complete Unicorn compiler and repeated bootstrap only after the language can express and own its source-processing data.

## Follow-up audit koreksi source — 2026-12-11

Catatan: beberapa pernyataan pada snapshot checkpoint ini tentang “tidak ada struct/field source-level” sudah stale terhadap source yang disertakan dalam arsip audit. Frontend kini memiliki deklarasi `struktur`, struct literal, nested field access/assignment; HIR memuat field projection/verifier; LLVM HIR memuat aggregate `insertvalue`/`extractvalue`. Ini **tidak** berarti dukungan struct/ownership sudah lengkap. Perify nested projection masih perlu integrasi menyeluruh dan cleanup owned `teks` belum tersedia; status struct yang akurat adalah **PARTIAL**. Test native strict-HIR untuk nested struct telah ditambahkan, tetapi belum dijalankan dalam lingkungan audit.

Follow-up source fixes:

- `vie-package::tree_hash()` sekarang mengecualikan hanya root `.sha256`; nested `.sha256` tetap ikut checksum. Regression tests ditambahkan.
- CLI `vie doc` menangani `Type::Struct` dan mendokumentasikan struktur/field; regression CLI test ditambahkan.
- Validator `validate_xfail.py` diperbaiki: target diagnostic yang telah disahkan `RESOLVED_DIAGNOSTIC_PRIORITY` kini diklasifikasikan `PASS_TARGET_RESOLVED`; target yang belum disahkan tetap memunculkan warning.

Validators statis/differential berhasil dijalankan ulang (997 case, 18/18 P2.6 mutants killed, 45-feature mega-contract, strict-HIR call-path, XFAIL validator `XFAIL=0 XPASS=0`). C header syntax check dan 77 file TOML juga lulus. Rust workspace gates dan tes Rust baru tidak dapat dijalankan karena environment audit tidak memiliki `cargo`, `rustc`, atau `rustfmt`. Detail status dan blocker tercatat di `docs/AUDIT-ARSIP-2026-12-11.md`.
