# Audit source Unicorn — 11 Desember 2026

> **Koreksi status bertanggal 2026-12-13:** Ini audit arsip historis, bukan status self-hosting terkini. Bootstrap dasar Stage 1→2→3 telah direproduksi dan IR Stage 2/3 identik. Compiler produksi/CLI `vie` dan jalur normal masih Rust; Stage 1 masih dibangun oleh Rust; self-hosting penuh belum selesai. Temuan AUD-009 di bawah tetap benar untuk arsip yang diaudit pada tanggalnya. Bukti terkini ada di [`UNICORN-SELF-HOSTING-STAGE2.md`](UNICORN-SELF-HOSTING-STAGE2.md).

## Ringkasan eksekutif

Arsip `Unicorn-Source.tar.gz` berisi workspace Rust bootstrap dengan frontend, compiler, runtime, standard library, build system, VPM, UIS, CLI, suite differential/mutation, dan dokumentasi audit. Source tidak perlu dibangun ulang dari nol: fondasi LLVM AOT, HIR, Perify, VPM lokal, UIS lokal, dan runtime C ABI sudah ada.

Status arsip pada 2026-12-11 adalah **PARTIAL** dan saat itu belum ada bukti self-hosting. Untuk status terbaru, lihat koreksi bertanggal di awal dokumen: bootstrap dasar Stage 1→2→3 telah terbukti, tetapi self-hosting penuh belum selesai. Klaim historis lain mengenai promosi HIR production, integrasi source-level seluruh runtime API, tipe agregat, dan multi-platform tetap dibatasi pada source arsip yang diaudit.

Perbaikan source dan harness dilakukan dalam checkpoint ini:

1. **VPM integrity:** hanya sidecar `.sha256` pada root paket yang dikecualikan dari tree hash. File bernama `.sha256` di subdirektori sekarang ikut menjadi konten paket dan perubahan isinya mengubah hash.
2. **CLI documentation:** formatter tipe sekarang menangani `Type::Struct(String)`, dan `vie doc` menyertakan deklarasi struktur beserta field.
3. **Differential validator:** `validate_xfail.py` sebelumnya menandai 12 target diagnostic yang sudah disahkan sebagai `RESOLVED_DIAGNOSTIC_PRIORITY` sebagai transisi yang belum direview. Classifier kini menerima `PASS_TARGET_RESOLVED` hanya ketika metadata resolusi eksplisit cocok; target tanpa resolusi tetap diperingatkan.

Regression test ditambahkan untuk VPM dan CLI. Satu integration test strict-HIR ditambahkan untuk konstruksi struktur bersarang, nested field read, nested field update, dan eksekusi native. Semua perubahan Rust tersebut **belum dapat dikompilasi atau dijalankan di lingkungan audit ini** karena `cargo`, `rustc`, dan `rustfmt` tidak tersedia.

## Inventaris dan arsitektur

| Komponen | Lokasi | Tanggung jawab aktual |
|---|---|---|
| Lexer, token, AST, parser | `crates/vie-syntax/` | Frontend source `.un`; grammar dan struktur AST |
| Semantic/type analysis | `crates/vie-compiler/src/lib.rs` | Validasi nama, tipe, fungsi, entry point, dan deklarasi struktur |
| HIR | `crates/vie-compiler/src/hir.rs` | Lowering AST ke representasi bertipe, binding/node identity, field projection, verifier |
| Perify | `crates/vie-compiler/src/perify.rs`, `src/perify/` | CFG, ownership/loan events, solver, place model, reborrow, cleanup |
| LLVM AOT | `crates/vie-compiler/src/llvm_hir.rs` | LLVM IR langsung dari HIR dan native build melalui Clang |
| Runtime ABI | `crates/vie-runtime/` | Allocator/free, owned UTF-8 buffers, stdin, file, stdout/stderr, environment, path |
| Standard library | `crates/vie-stdlib/` | Registry/intrinsic standard library yang masih sempit, termasuk operasi matematika dasar |
| Build dan import | `crates/vie-build/` | Manifest `.vie`, graph import lokal, build/run, integrasi cache VPM |
| Package manager | `crates/vie-package/`, `toolchain/vpm/` | `.vmd`, lockfile, resolver, local registry, SHA-256, cache/install |
| Installer | `toolchain/uis/` | Deteksi host, manifest, install/verify/upgrade/repair/uninstall lokal |
| CLI | `toolchain/vie/` | `new/init`, `check`, `build`, `run`, `clean`, `fmt`, `doc`, `doctor`, `version`, `target`, `test`, `lint` |
| Quality evidence | `tests/differential/`, `tests/runtime/`, `crates/*/tests/` | Case inventory, mutation suites, compiler tests, C ABI smoke harness |

Jalur target yang tertulis pada source adalah:

`source .un → lexer/parser → AST → semantic analysis/lowering → HIR → HIR verification/Perify/folding → LLVM IR → Clang/linker → native executable`.

Jalur strict-HIR tersedia sebagai Cargo feature `strict-hir`. Feature itu belum menjadi default production path.

## Temuan audit

### AUD-001 — VPM melewatkan nested `.sha256` dari integrity hash

- **Dampak:** perubahan konten nested file bernama `.sha256` tidak mengubah checksum paket. Ini membuka false-negative pada pemeriksaan perubahan konten registry/cache.
- **Akar masalah:** `gather()` sebelumnya melewatkan semua basename `.sha256`, tanpa membedakan root sidecar yang dibuat publisher dengan file di subdirektori.
- **Perubahan:** pengecualian kini memakai path relatif dan hanya mengecualikan `root/.sha256`.
- **Regression:** `tree_hash_excludes_only_the_root_integrity_sidecar` menguji root sidecar tidak masuk hash, tetapi `src/nested/.sha256` masuk hash. Test integrasi VPM juga menerbitkan `src/.sha256`, lalu mengubahnya dan memastikan `resolve()` menolak package yang checksum-nya tidak cocok.
- **Status:** IMPLEMENTED; eksekusi Rust test BLOCKED oleh toolchain yang tidak tersedia.

### AUD-002 — CLI tidak menangani tipe `Struct`

- **Dampak:** `vie-syntax::Type` mempunyai varian `Struct(String)`, sementara `toolchain/vie/src/main.rs::type_name()` belum menangani varian itu dalam `match` exhaustive. Ini merupakan compile blocker untuk crate CLI saat enum tersebut ada.
- **Perubahan:** `type_name()` kini mengembalikan `String`, menangani semua varian tipe, dan mengembalikan nama struktur untuk `Type::Struct`. `render_docs()` sekarang menghasilkan section `Struktur` dan daftar field.
- **Regression:** test `doc_generates_signatures_from_a_validated_module_graph` diperluas untuk struktur, field, parameter struktur, return structure, dan fungsi scalar.
- **Status:** IMPLEMENTED; cargo build/test BLOCKED oleh toolchain yang tidak tersedia.

### AUD-003 — Dukungan `struct` sudah ada, tetapi belum end-to-end terverifikasi

Source memuat deklarasi struktur, struct literal, nested field access, field assignment, HIR field projection, verifier tipe proyeksi, dan LLVM `insertvalue`/`extractvalue`. Namun:

- Lowering Perify untuk operasi field masih mereduksi akses ke binding akar pada jalur yang diaudit; place conflict belum sepenuhnya membawa nested projection dari source.
- `validate_structs` membatasi field tertentu seperti `teks`/`void`, karena cleanup/drop owned text belum lengkap.
- Bukti dalam arsip lebih kuat untuk komponen individual/model internal daripada tes native end-to-end struktur bersarang.
- Test native strict-HIR untuk nested struct dan field update sudah ditambahkan, tetapi belum dapat dijalankan.

**Status: PARTIAL.** Jangan menyebut aggregate ownership/borrowing atau seluruh struct semantics sebagai VERIFIED.

### AUD-004 — Differential validator tidak menghormati resolusi diagnostic yang telah dicatat

- **Dampak:** `tests/differential/validate_xfail.py` gagal pada `DIFF-LIN-059` meskipun manifest merekam `observed_diagnostic = expected_target`, `resolution_status = RESOLVED_DIAGNOSTIC_PRIORITY`, dan `transition_status = PASS_TARGET_RESOLVED`. Ini adalah ketidaksesuaian validator terhadap status bukti yang telah disahkan, bukan perbedaan hasil compiler.
- **Akar masalah:** classifier lama selalu mengklasifikasikan observed target sebagai `EXPECTED_DIAGNOSTIC_TRANSITION_DETECTED` dan tidak mempertimbangkan `resolution_status`.
- **Perubahan:** classifier baru mengembalikan `PASS_TARGET_RESOLVED` hanya jika `resolution_status` eksplisit menyatakan `RESOLVED_DIAGNOSTIC_PRIORITY`. Target diagnostic tanpa resolusi eksplisit tetap memunculkan warning dan tidak diterima sebagai pass.
- **Regression:** helper transition diuji untuk current, target-unresolved, target-resolved, dan diagnostic tak dikenal.
- **Verifikasi:** `python3 tests/differential/validate_xfail.py` lulus, melaporkan `XFAIL=0 XPASS=0 current_variance=0 target_transition=0`.
- **Status:** IMPLEMENTED dan VERIFIED untuk Python validator.

### AUD-005 — HIR strict tersedia, tetapi belum menjadi production default

`strict-hir` memiliki jalur `compile()` khusus yang memvalidasi HIR, menjalankan HIR Perify/folding, dan menghasilkan modul tanpa adapter AST. Audit source-call-path strict-HIR lolos. Namun konfigurasi default `compile()` masih menjalankan semantic analysis dan keputusan Perify melalui jalur AST, lalu menggunakan HIR/adapter untuk codegen. HIR promotion gate belum terpenuhi; AST/HIR parity dan jalur produksi belum layak dipromosikan.

**Status: PARTIAL.** Jangan menghapus backend pembanding AST atau mengganti default sebelum gate independen terpenuhi.

### AUD-006 — Runtime C ABI belum sama dengan source-level API

Runtime menyediakan header C dan fungsi ABI untuk alokasi/dealokasi, owned UTF-8, baca baris, file read/write, stdout/stderr, environment, dan path existence. Tetapi:

- `vie-runtime` belum otomatis ditautkan ke executable compiler dalam jalur standar yang didokumentasikan.
- `vin`, `vfin`, `vfout`, dan `vferr` belum callable sebagai API source-level Unicorn.
- `vout`/`verr` pada jalur compiler saat ini memiliki lowering langsung ke libc; ini bukan bukti integrasi C ABI runtime.
- Owned `teks`, typed I/O error, dan cleanup penuh belum selesai.

**Status: PARTIAL.** C header syntax check saja tidak membuktikan linking/runtime ABI.

### AUD-007 — Language core masih belum lengkap

- Primitive scalar yang terlihat di `Type`: `void`, `i32`, `i64`, `f64`, `bool`, `teks`, `karakter`; ditambah `Struct(String)`.
- Function/control flow dan sebagian ownership/borrow semantics sudah ada.
- Enum + payload, tuple source-level, array, dynamic collection, generic types, dan full UTF-8 owned-string lifecycle belum selesai/terhubung secara menyeluruh.
- `vum` lifetime/region analysis penuh belum diimplementasikan sebagai sistem lifetime lengkap.
- Partial move dan nested place projections belum terbukti end-to-end pada seluruh pipeline.

**Status: PARTIAL.** Parser/AST support tidak dianggap cukup tanpa type check, HIR, Perify, cleanup, LLVM, link, dan native run yang lulus.

### AUD-008 — VPM dan UIS masih local-first

VPM yang ada mencakup metadata `.vmd`, constraint versi numeric, backtracking resolver, lockfile deterministik, local directory registry, SHA-256, cache, install, dan import integration. Registry remote, auth, tanda tangan publisher, prerelease SemVer, dan distribusi remote belum tersedia.

UIS mencakup deteksi target, manifest, validasi checksum, install lokal, verify, upgrade, repair, uninstall. Remote download/mirror, signature chain, rollback lintas proses yang lebih kuat, dan validasi multi-platform belum terbukti. Pemetaan nama target dalam source bukan bukti target tersebut berhasil dibangun/dijalankan.

**Status: PARTIAL.** Host Android/AArch64 adalah satu-satunya platform yang dilaporkan telah diuji build/runtime pada bukti arsip.

### AUD-009 — Self-hosting belum dimulai pada snapshot arsip 2026-12-11

Pada arsip 2026-12-11, workspace menggunakan compiler bootstrap Rust. Arsip saat itu tidak menunjukkan compiler `.un` yang membangun dirinya kembali atau bootstrap clean-room.

**Status pada snapshot: BLOCKED / NOT STARTED.** Ini bukan status terkini; bootstrap Rust tetap dipertahankan.

### AUD-010 — Beberapa dokumentasi audit historis sudah stale

Checkpoint ekosistem dan sejumlah laporan Perify yang lebih lama menyatakan struktur/field source-level belum ada. Source dalam arsip kini sudah memuat struktur, nested field AST/HIR dan LLVM aggregate operations. Koreksi ini tidak membuktikan Perify nested place atau native execution telah selesai; status aktual adalah PARTIAL seperti AUD-003. Dokumen historis dipertahankan sebagai rekaman pada snapshot asal dan diberi catatan koreksi, bukan dihapus.

## Quality-gate run pada lingkungan audit

### Berhasil dijalankan

| Pemeriksaan | Hasil | Batas bukti |
|---|---|---|
| `tests/differential/validate.py` | PASS — 997 kasus unik; P2.6 18/18 mutan terbunuh, 0 survived, 0 invalid | Validasi inventory/evidence yang tersedia; bukan test compile Rust baru |
| `tests/differential/validate_xfail.py` | PASS — XFAIL=0, XPASS=0, 0 variance, 0 unresolved target transition | Menguji konsistensi klasifikasi XFAIL/diagnostic transition dan status resolusi manifest |
| `tests/differential/validate_contract.py` | PASS | Pemeriksaan kontrak source; tidak ada GitHub Actions workflow, jadi enforcement lokal |
| `tests/differential/validate_mega_contract.py` | PASS — 45 fitur, 997 kasus stabil, 45 mutant, 6 gate | Validasi kontrak/inventori |
| `tests/differential/audit_strict_hir.py` | PASS | Audit source call-path; bukan runtime native test |
| Clang C syntax check pada `native_abi.c` | PASS (`clang -std=c11 -Wall -Wextra -Werror -fsyntax-only`) | Header dan deklarasi C lolos parse; tidak link ke Rust staticlib |
| TOML parse | PASS — 77/77 file | Parser config Python `tomllib`; bukan Cargo metadata resolution |

### BLOCKED — toolchain tidak tersedia

`cargo`, `rustc`, dan `rustfmt` tidak ditemukan pada `PATH` maupun instalasi toolchain yang tersedia dalam lingkungan ini. Karena itu belum dapat dijalankan setelah perubahan:

- `cargo fmt --all -- --check`
- `cargo test --workspace`
- `cargo test --workspace --no-default-features --features strict-hir`
- `cargo clippy --workspace --all-targets -- -D warnings`
- compiler/CLI integration tests yang baru ditambahkan
- mutation runners yang mengompilasi mutant Rust
- runtime C ABI link-and-run (`tests/runtime/run_native_abi.sh`)
- VPM dan UIS Rust integration/CLI tests
- native executable smoke tests dari source yang baru diubah

Satu audit mutation inventory sempat berhenti karena subprocess `cargo` tidak ditemukan. Itu dicatat sebagai **BLOCKED oleh lingkungan**, bukan sebagai kegagalan mutasi pada implementasi.

## Status akhir berdasarkan bukti

| Area | Status | Alasan utama |
|---|---|---|
| Lexer/parser/AST | IMPLEMENTED | Source frontend tersedia; keseluruhan grammar belum memenuhi seluruh target |
| Scalar type/function/control flow | IMPLEMENTED | Ada jalur compiler dan tes historis; re-run Rust tidak tersedia di lingkungan ini |
| Struct syntax/HIR/LLVM | PARTIAL | Implementasi komponen ada; nested Perify/cleanup/native test belum terverifikasi |
| Enum/tuple/array/collections/generics | BLOCKED | Belum tersedia sebagai jalur native lengkap |
| AST Perify subset | IMPLEMENTED | CFG/loan solver dan evidence historis tersedia untuk subset |
| HIR Perify + no-fallback | PARTIAL | Strict feature ada; opt-in dan promotion gate belum lulus |
| VPM local | IMPLEMENTED | Registry/resolver/cache/integrasi tersedia; perubahan hash baru belum di-run di Rust |
| VPM remote/security distribution | BLOCKED | Protocol/auth/signature belum ada |
| UIS local | IMPLEMENTED | Local lifecycle tersedia dalam source; re-run test tak mungkin di sini |
| UIS multi-platform/remote | BLOCKED | Tidak tervalidasi/tersedia |
| Runtime C ABI | PARTIAL | Implementasi ABI dan C test ada; link/run baru belum dilaksanakan |
| Source-level runtime API | BLOCKED | API stream/file belum dihubungkan seluruhnya |
| Self-hosting pada snapshot arsip | BLOCKED | Belum dimulai pada 2026-12-11; bootstrap Rust tetap wajib. Lihat koreksi status terkini di awal dokumen. |
| Android AArch64 | IMPLEMENTED historically | Ada bukti historis build/runtime; bukan re-run sesi audit ini |
| Linux/Windows/macOS/ARMv7/RISC-V | BLOCKED | Mapping target bukan bukti build dan run |

## Prioritas teknis berikutnya

1. Jalankan seluruh workspace/test/clippy/fmt gates pada environment dengan Rust edition 2024 toolchain tersedia; perbaiki compile/test failures sebelum perubahan lebih luas.
2. Lengkapi Perify source `Place`/projection untuk field bersarang dan reborrow; sinkronkan AST/HIR, diagnostik, CFG, cleanup, partial move.
3. Buktikan struct nested pada strict-HIR dengan native execution, lalu tambahkan perbandingan AST/HIR dan mutation untuk projection.
4. Implementasikan owned UTF-8 `teks`, deterministic drop/cleanup, error/result contract, serta binding source API runtime.
5. Integrasikan runtime staticlib secara eksplisit ke linker dan buktikan seluruh `vin/vout/verr/vfout/vfin/vferr` dalam executable native.
6. Lengkapi enum/tuple/array/dynamic collection/generics dari type checking sampai executable.
7. Baru setelah gate HIR, runtime, dan language core tercapai: implementasikan compiler `.un`, stage bootstrap, rebuild compiler, reproducibility, dan clean-room bootstrap.
8. Validasi platform satu per satu; jangan mengubah label status target hanya berdasarkan LLVM target triple atau host detection.

## Checkpoint perubahan source pada arsip kerja

- `crates/vie-package/src/lib.rs` — fix root-only `.sha256` exclusion dan regression tests.
- `toolchain/vie/src/main.rs` — `Type::Struct` rendering + struktur pada docs.
- `toolchain/vie/tests/cli.rs` — regression docs tipe struktur dan signature.
- `crates/vie-compiler/tests/hir_production_no_ast.rs` — native strict-HIR nested struct regression.
- `tests/differential/validate_xfail.py` — koreksi transisi diagnostic target yang telah disahkan.
- `README.md`, `docs/STATUS.md`, dan checkpoint ekosistem — koreksi status/dokumentasi.

**Peringatan verifikasi:** perubahan di atas merupakan checkpoint source yang siap diuji, belum diklaim `VERIFIED` sampai Cargo test berhasil dijalankan pada toolchain yang sesuai.
