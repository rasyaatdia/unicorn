# Unicorn — Type System & Ownership Audit

**Tanggal:** 2026-12-11  
**Basis:** `Unicorn-Source.zip` yang diberikan pada percakapan ini.  
**Status:** PARTIAL — dua perbaikan type-system dan satu perbaikan urutan evaluasi HIR telah diterapkan pada source kerja; Cargo verification belum dapat dijalankan di lingkungan audit.

> **Catatan status self-hosting 2026-12-13:** Pernyataan di bawah mengenai self-hosting adalah snapshot 2026-12-11. Bootstrap dasar Stage 1→2→3 kini terbukti dan IR Stage 2/3 identik. CLI produksi dan jalur normal masih berbasis Rust; Stage 1 masih memerlukan bootstrap Rust, sehingga self-hosting penuh belum tercapai. Bukti terbaru: [`UNICORN-SELF-HOSTING-STAGE2.md`](UNICORN-SELF-HOSTING-STAGE2.md).

## Ringkasan

Audit source menemukan tiga masalah konkret:

1. Parameter fungsi bertipe `void` lolos `validate_signature_types`, padahal codegen membentuk parameter LLVM memakai `llty(Type::Void) == "void"`. Ini menghasilkan tipe parameter LLVM yang tidak valid.
2. Strict-HIR dapat menerima binding lokal bertipe `void` dari ekspresi seperti `buat kosong = pastikan(benar)`. HIR verifier hanya memeriksa kompatibilitas tipe dan sebelumnya menerima `void == void`, sementara backend akan mencoba membuat storage `alloca void`.
3. HIR menormalkan named Struct initializer menjadi urutan deklarasi field. Backend AST dan Perify AST memprosesnya dalam urutan source. Initializer yang memanggil fungsi dengan efek samping dapat menghasilkan output berbeda antara AST dan strict-HIR; urutan move/read juga bisa berbeda.

Perbaikan source dilakukan untuk ketiganya. Namun hasil belum dinyatakan VERIFIED karena `cargo`, `rustc`, dan `rustfmt` tidak tersedia di lingkungan pemeriksa ini dan akses jaringan ke distribusi Rust tidak tersedia.

## Perubahan source

### TYPE-021 — Tolak parameter `void`

- `validate_signature_types` sekarang menolak parameter bertipe `void` dengan `VUE-TYPE-021`. Fungsi ini digunakan oleh compiler default dan strict-HIR.
- `hir::verify` mengulangi pemeriksaan secara defensif dan menolak parameter `void` HIR dengan `VUE-HIR-049`.
- HIR verifier juga memvalidasi deklarasi Struct dan referensi Struct pada parameter/hasil fungsi, sehingga verifier HIR publik tidak hanya mengandalkan jalur `compile()`.
- Test default ditambahkan untuk penolakan parameter `void`; test strict-HIR mencakup penolakan source dan manipulasi HIR yang sengaja dibuat invalid.

### TYPE-022 — Tolak local binding `void` pada HIR

- `hir::verify` sekarang menolak `HirBinding` lokal bertipe `void` dengan `VUE-HIR-052` sebelum backend dapat mencoba membuat storage.
- Regression test strict-HIR ditambahkan untuk `buat kosong = pastikan(benar)`.
- Compiler default sebelumnya telah menolak local `void` melalui `VUE-TYPE-017`.

### HIR-STRUCT-EVAL — Pertahankan urutan evaluasi named initializer

- Representasi `HirExprKind::Construct` sekarang menyimpan pasangan `(field_index, expression)` dalam urutan source, bukan hanya daftar ekspresi yang dinormalisasi ke urutan deklarasi.
- Lowering, HIR Perify traversal, constant-fold traversal, AST adapter, dan LLVM HIR backend disesuaikan untuk menggunakan indeks layout tanpa mengubah urutan evaluasi.
- HIR verifier memeriksa indeks di luar batas, indeks ganda, dan field yang tidak terisi; regression test juga memalsukan indeks field agar verifier membuktikan penolakannya.
- Test native strict-HIR diperluas agar initializer out-of-order memanggil fungsi yang mencetak nilai; ekspektasinya mencerminkan urutan penulisan source.
- Test tambahan membandingkan output native backend AST dan HIR pada program yang sama.

**Kontrak yang ditetapkan:** named Struct initializer dievaluasi dari kiri ke kanan sesuai urutan source. Nilai tetap disimpan ke slot layout sesuai urutan deklarasi Struct.

## Status type system berdasarkan source

| Area | Status source | Batas yang terlihat |
|---|---|---|
| `i32`, `i64`, `f64`, `bool`, `karakter` | Implemented subset | Tidak ada conversion API umum; `f64` tidak dikonversi implisit dari integer. |
| `teks` | Implemented subset | String literal dan operasi output ada; owned string lifecycle/runtime source API belum terintegrasi penuh. |
| `void` | Return/procedure type | Tidak boleh menjadi parameter, local binding, atau Struct field. |
| Function signature | Implemented subset | Parameter/result scalar dan Struct tersedia; generic/overload belum tersedia. |
| Struct | Partial | Named initializer, nested fields, field read/write; `teks` field ditolak dan cleanup aggregate belum lengkap. |
| Enum, tuple, array, collection, generic | Not implemented end-to-end | Tidak tersedia sebagai native pipeline lengkap. |

## Status ownership / Perify berdasarkan source

### Yang telah tersedia

- Status owner `alive`, `moved`, dan `maybe moved`.
- CFG untuk branch, loop, return, break, dan continue.
- Binding identity untuk menangani shadowing.
- Shared/exclusive loan, reborrow, suspend/resume, end-loan, dan pemeriksaan konflik untuk subset local binding.
- Solver ownership dan loan fixed-point serta regression/mutation evidence pada corpus yang disertakan.

### Batas penting

- AST dan HIR Perify builder saat ini membuat loan `Place` pada binding root dengan `projections: Vec::new()`.
- Field expression ditelusuri ke binding root; `AssignField` diubah menjadi `WritePlace(root)`. Jadi field update diperlakukan sebagai akses terhadap owner aggregate secara keseluruhan.
- Model `Projection` dan overlap punya unit/oracle coverage. Fakta field-disjoint kini dikunci ke root binding **dan seluruh parent projection path** agar bukti layout satu nested Struct tidak bocor ke Struct lain yang kebetulan memakai indeks field sama. Namun jalur source CFG belum memetakan nested field loan/read/write/move menjadi projection-aware place.
- Borrow saat ini hanya diterima langsung dari binding; field borrow belum tersedia.
- `vlih` harus memindahkan binding langsung; partial field move belum didukung dan harus tetap ditolak.
- `vum` belum merupakan sistem lifetime/region penuh.

Konsekuensinya: perilaku root-level saat ini konservatif untuk fitur borrow yang tersedia, tetapi belum membuktikan disjoint field borrowing, field-level move, ataupun aggregate cleanup. Hardening `LayoutFacts` ini hanya menyiapkan fondasi internal dan bukan dukungan source-level. Jangan promosikan klaim ownership Struct lebih luas dari cakupan itu.

## HIR / production architecture

- `strict-hir` tetap feature opt-in.
- `compile()` default masih menjalankan keputusan semantic dan produksi Perify melalui AST; HIR belum dipromosikan menjadi default.
- Strict-HIR source call-path audit dalam arsip lulus dengan catatan frontend dan solver netral bersama masih digunakan.
- Jangan menghapus adapter/backend AST sebelum gate differential, mutation, dan coverage promosi HIR terpenuhi.

## Tambahan coverage ABI Struct (menunggu Cargo di Termux)

Regression test baru menambahkan:
- Nested Struct sebagai parameter fungsi dan nilai balik by-value pada AST dan strict-HIR.
- Mutasi field parameter Struct sebelum dikembalikan.
- Nested field read setelah function round-trip.
- Penolakan Struct argument yang salah tipe dan Struct return yang salah tipe pada jalur default dan strict-HIR.

Test ini sudah ditambahkan ke source, tetapi belum dieksekusi karena Rust toolchain tidak tersedia di environment audit. Jangan tandai ABI Struct baru ini PASS sebelum test berjalan di Termux.

## Validator yang dapat dijalankan pada environment ini

| Pemeriksaan | Hasil |
|---|---|
| `tests/differential/validate.py` | PASS — 997 kasus unik; P2.6 mutation inventory 18/18 killed |
| `tests/differential/validate_xfail.py` | PASS — XFAIL=0, XPASS=0, current variance=0, target transition=0 |
| `tests/differential/validate_contract.py` | PASS — validasi kontrak source; tidak ada GitHub Actions workflow |
| `tests/differential/validate_mega_contract.py` | PASS — 45 fitur, 997 kasus, 45 mutan, 6 gate |
| `tests/differential/audit_strict_hir.py` | PASS — audit call path strict-HIR sesuai cakupannya |
| Cargo/rustfmt/clippy/native tests setelah patch | BLOCKED — executable Rust toolchain tidak tersedia |

Validator Python memeriksa corpus/kontrak/audit source; mereka **bukan** pengganti compiler build, Rust unit tests, Clippy, atau native execution.

## Quality gates wajib pada Termux

Jalankan pada checkout Termux setelah menyalin perubahan:

```bash
cargo fmt --all
cargo fmt --all -- --check
cargo test --workspace
cargo test --workspace --no-default-features --features strict-hir
cargo clippy --workspace --all-targets -- -D warnings
cargo test -p vie-compiler perify::
```

Kemudian periksa `git diff --check`, `git status --short`, dan `git diff` sebelum commit. Jangan commit sampai seluruh gates di atas lulus dan review diff dilakukan.

## Keputusan

- Parameter `void`: FIXED IN SOURCE — NEEDS CARGO VERIFICATION.
- Local binding `void` pada strict-HIR: FIXED IN SOURCE — NEEDS CARGO VERIFICATION.
- Named Struct initializer evaluation order AST/HIR: FIXED IN SOURCE — NEEDS CARGO + NATIVE VERIFICATION.
- Struct projection-aware ownership dan partial move: NOT IMPLEMENTED.
- Full lifetime/region, owned text cleanup, runtime source API integration: NOT IMPLEMENTED / PARTIAL.
- HIR production default: NOT PROMOTED.
- Self-hosting pada snapshot 2026-12-11: NOT STARTED; lihat koreksi status terbaru di awal dokumen.

**Status keseluruhan milestone: PARTIAL.** Source mendapat perbaikan konkret, tetapi belum boleh disebut lulus sampai Rust quality gates dan native execution test berjalan di Termux.
