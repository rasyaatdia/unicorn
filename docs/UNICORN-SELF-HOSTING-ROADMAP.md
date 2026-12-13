# Roadmap Self-Hosting Unicorn

Dokumen ini menjelaskan arsitektur bootstrap, hasil audit kesiapan self-hosting, subset bahasa minimum, klasifikasi blocker, tahapan bootstrap Stage 0–3, cara membangun dan menguji setiap tahap, serta kriteria keberhasilan self-hosting Unicorn.

## 1. Definisi Self-Hosting yang Sah

Status bootstrap saat ini: **bootstrap self-hosting dasar Stage 1 -> Stage 2 -> Stage 3 terbukti**; LLVM IR Stage 2 dan Stage 3 identik byte-per-byte pada reproduksi yang terdokumentasi. Ini belum berarti self-hosting penuh atau bahwa compiler produksi sudah bebas Rust. Kriteria penuh yang direncanakan tetap:
1. **Stage 0 -> Stage 1**: Compiler bootstrap Rust (`vie`) mengompilasi source compiler Unicorn (`.un`) menjadi binary native `unicorn-stage1`.
2. **Stage 1 -> Stage 2**: `unicorn-stage1` mengompilasi source compiler Unicorn yang sama menjadi binary native `unicorn-stage2` tanpa melibatkan Rust.
3. **Stage 2 -> Stage 3**: `unicorn-stage2` mengompilasi ulang source compiler Unicorn yang sama menjadi binary native `unicorn-stage3`.
4. **Verifikasi Kesetaraan & Reproducibility**: `unicorn-stage2` dan `unicorn-stage3` dapat dijalankan, lolos pengujian kesetaraan perilaku pada suite program uji, dan menghasilkan output LLVM IR / executable yang konsisten secara berulang.

Stage 0 -> Stage 1 masih memakai compiler bootstrap Rust. CLI produksi `vie` dan jalur compiler normal masih berbasis Rust; Rust belum dihapus dan self-hosting penuh belum selesai.

## 2. Arsitektur Bootstrap dan Prinsip Inti

- **Jalur produksi**: AST tetap menjadi jalur produksi default sampai strict-HIR terbukti penuh; strict-HIR tetap independen dari semantic checker AST dan CFG builder Perify AST.
- **Model eksekusi**: Tidak menggunakan GC dan tidak menjadikan VM/interpreter/JIT sebagai model eksekusi utama. Compiler menghasilkan LLVM IR langsung lalu ditautkan melalui `clang` ke executable native host (prioritas utama: **Android AArch64 via Termux**).
- **Ownership**: Perify tetap menjadi pemeriksa ownership dan borrowing saat compile-time.
- **API publik**: Mempertahankan `vout`, `vin`, `verr`, `vfout`, `vfin`, `vferr` serta sintaks publik Unicorn.
- **Portabilitas masa depan**: Target triple diambil secara dinamis (`clang -dumpmachine`), sehingga arsitektur dapat diperluas ke Linux, Windows, macOS, ARM, x86-64, dan RISC-V setelah masing-masing host diuji.

## 3. Audit Kesiapan dan Klasifikasi Blocker

### A. Sudah Tersedia & Terbukti
- **Frontend (`vie-syntax`)**: Lexer dan parser untuk `fungsi`, `struktur`, `masukan <...>`, `buat`, `ubah`, `kembalikan`, `jika`/`jika tidak`, `selama`, `hentikan`, `lanjutkan`, `vout`, `verr`, `pastikan`, `vpin`, `vpinm`, `vakh`, `vlih`, `*`, tipe skalar (`i32`, `i64`, `f64`, `bool`, `karakter`, `teks`, `void`), dan `rujukan<T>` / `rujukan_eksklusif<T>`.
- **Semantic & Perify (`vie-compiler`)**: Type checking skalar & `struktur`, Perify ownership/borrowing/field-ownership/Phase 3A–3E Struct references pada AST dan strict-HIR.
- **Build Multi-file (`vie-build`)**: Resolusi `masukan <modul>` rekursif lokal dengan deteksi siklus.
- **Runtime Builtins (AST + strict-HIR)**: `vfin`, `vfout`, `vferr`, `vin`, `varg_jumlah`, `varg`, `vexec`, `teks_panjang`, `teks_byte`, `teks_sama`, `teks_gabung`, `teks_potong`, `i32_ke_teks`, `teks_ke_i32`, `byte_ke_teks`, `daftar_i32_*`, `daftar_teks_*`, serta field `teks` di dalam `struktur`.

### B. BLOCKER (Wajib untuk Vertical Slice & Stage 1)
1. **Koleksi Dinamis & StringBuilder**: `daftar_i32_*` dan `daftar_teks_*` (termasuk `daftar_teks_gabung` O(N)) — *diimplementasikan di `RUNTIME_PREAMBLE` + `hir.rs` + `llvm_hir.rs`*.
2. **Paritas strict-HIR untuk Runtime Builtins**: `llvm_hir.rs` dan `hir.rs` kini mendukung `builtin_signature`, `RUNTIME_PREAMBLE`, dan `@main(argc, argv)`.
3. **Field `teks` dalam `struktur`**: Diaktifkan di `vie-compiler` agar struct compiler (`Token`, `Simbol`, dsb.) dapat menyimpan `teks`.
4. **Compiler Self-Hosted `.un` (`compiler/`)**: Implementasi bertahap mulai dari vertical slice pertama (lexer -> parser -> semantic -> LLVM IR codegen -> `clang` via `vexec`) hingga mencakup seluruh subset yang dipakai compiler itu sendiri.

### C. REQUIRED (Untuk Stage 1 -> Stage 2 Penuh)
1. Dukungan di compiler `.un` untuk seluruh fitur yang dipakainya sendiri: `masukan` rekursif, `struktur` (deklarasi, konstruksi, akses & mutasi field), `fungsi`, rekursi, `buat`/`ubah`, `jika`/`jika tidak`, `selama`/`hentikan`/`lanjutkan`, seluruh operator aritmetika/logika/perbandingan, `karakter`, `teks`, `i32`, `i64`, `bool`, `void`, `vout`, `verr`, `pastikan`, serta seluruh runtime builtins (`vfin`, `vfout`, `varg*`, `vexec`, `teks_*`, `daftar_*`).
2. Penanganan error dan diagnostik baris/kolom yang jelas di compiler `.un`.
3. Parity check perilaku antara output executable hasil `vie` (Rust) dan hasil `unicorn-stage1` (`.un`).

### D. OPTIONAL (Pasca Self-Hosting Bootstrap Dasar)
- Generics, traits, `enum` / pattern matching (`cocok`), closures.
- Implementasi ulang penuh Perify borrow-checker di dalam `.un` (dapat ditambahkan bertahap setelah bootstrap dasar berulang terbukti).
- Dukungan lintas platform teruji (Linux x86-64, macOS, Windows, RISC-V).
- Self-hosting `vpm` dan `uis`.

## 4. Subset Bahasa Minimum untuk Compiler `.un`

Compiler Unicorn pertama di `compiler/` ditulis hanya dengan subset stabil berikut:
- **Tipe**: `void`, `i32`, `i64`, `bool`, `karakter`, `teks`, `struktur` (field skalar, `teks`, dan nested `struktur`).
- **Kontrol & Deklarasi**: `fungsi`, `buat`, `ubah`, `kembalikan`, `jika`, `jika tidak`, `selama`, `hentikan`, `lanjutkan`.
- **Modularitas**: `masukan <modul>` (dengan penamaan simbol unik per modul, misalnya prefiks `lex_`, `parse_`, `ir_`).
- **Builtins**: `vout`, `verr`, `pastikan`, `vfin`, `vfout`, `vferr`, `vin`, `varg_jumlah`, `varg`, `vexec`, `teks_*`, `i32_ke_teks`, `teks_ke_i32`, `byte_ke_teks`, `daftar_i32_*`, `daftar_teks_*`.

## 5. Struktur Source Compiler Self-Hosted (`compiler/`)

```
compiler/
  project.vie          # Manifest proyek VBM (name = "unicorn_self")
  src/
    main.un            # Entry point CLI: baca argumen, muat source & masukan, panggil pipeline, tulis .ll, jalankan clang
    loader.un          # Resolusi modul rekursif, path relatif, pencegahan duplikat, dan deteksi siklus
    lexer.un           # Tokenizer sumber .un -> daftar token (jenis, teks, baris) + deteksi error karakter
    parser.un          # Parser recursive-descent -> arena node AST (daftar_i32 / daftar_teks) + struct/import
    runtime_ir.un      # Emisi RUNTIME_PREAMBLE LLVM IR & kontrak builtins (vfin, vfout, vferr, varg*, vexec, teks_*, daftar_*)
    perify_cfg.un      # Phase 4: Pembangun CFG, BindingId, scope shadowing, LoanInfo, dan verifier CFG
    perify_solver.un   # Phase 4: Dataflow fixed-point solver (Alive/Moved/MaybeMoved, may/def loan, overlap, diagnostik)
    perify.un          # Phase 4: Entry point perify_check_program sebelum codegen
    codegen.un         # Emitter LLVM IR untuk fungsi, struktur, nested struct, referensi, kontrol alur, dan ekspresi
```

## 6. Tahapan Bootstrap dan Cara Menguji

### Tahap 1 — Vertical Slice & Stage 1 (Terbukti)
1. Bangun compiler `.un` dengan bootstrap Rust:
   ```bash
   cargo run -p vie -- build compiler -o target/unicorn-stage1
   ```
2. Uji `unicorn-stage1` mengompilasi program `.un` nyata menjadi executable native AArch64:
   ```bash
   ./target/unicorn-stage1 compiler/tests/uji_slice.un --target 'aarch64-unknown-linux-android24' --data-layout 'e-m:e-p270:32:32-p271:32:32-p272:64:64-i8:8:32-i16:16:32-i64:64-i128:128-n32:64-S128-Fn32' -o target/uji_slice_bin
   ./target/uji_slice_bin
   ```
   Untuk host lain, ganti target dan layout dengan nilai aktual dari `vie target`. Perintah ini contoh smoke test terpisah; reproduksi bersih Stage 1→2→3 memakai nama output unik pada prosedur Tahap 3.

### Tahap 2 — Perluasan subset compiler self-hosted (Terbukti untuk compiler bootstrap)
`compiler/src/` telah mendukung `masukan` rekursif (dengan resolusi relatif, pencegahan import berulang/diamond, dan deteksi siklus), `struktur` (deklarasi, konstruksi, akses & mutasi field, nested struct, field `teks`), serta seluruh runtime builtins (`daftar_*`, `teks_*`, `vfin`, `vfout`, `vferr`, `vin`, `varg*`, `vexec`).

### Tahap 3 — Bootstrap Berulang (Stage 1 -> Stage 2 -> Stage 3) (Terbukti di Android AArch64 Termux)

Prosedur berikut memakai nama output baru dan menolak melanjutkan jika output tersebut sudah ada, supaya keberhasilan tidak bergantung pada artefak lama. `vie target` memberikan triple dan data layout host; gunakan nilai aktual dari host yang sama.
```bash
set -eu
TARGET='aarch64-unknown-linux-android24'
LAYOUT='e-m:e-p270:32:32-p271:32:32-p272:64:64-i8:8:32-i16:16:32-i64:64-i128:128-n32:64-S128-Fn32'
S1=target/unicorn-bootstrap-20261213-stage1
S2=target/unicorn-bootstrap-20261213-stage2
S3=target/unicorn-bootstrap-20261213-stage3
test ! -e "$S1" && test ! -e "$S2" && test ! -e "$S3"
test ! -e "$S2.ll" && test ! -e "$S3.ll"

# Stage 1 (native executable dibangun oleh bootstrap Rust)
cargo run -p vie -- build compiler -o "$S1"
test -x "$S1"

# Stage 2 (native executable dibangun oleh Stage 1)
"$S1" compiler/src/main.un --target "$TARGET" --data-layout "$LAYOUT" -o "$S2"
test -x "$S2" && test -s "$S2.ll"

# Stage 3 (native executable dibangun oleh Stage 2)
"$S2" compiler/src/main.un --target "$TARGET" --data-layout "$LAYOUT" -o "$S3"
test -x "$S3" && test -s "$S3.ll"

# Verifikasi IR identik; diff exit 0 berarti sama.
cmp "$S2.ll" "$S3.ll"
sha256sum "$S2.ll" "$S3.ll"
```
Lihat [UNICORN-SELF-HOSTING-STAGE2.md](UNICORN-SELF-HOSTING-STAGE2.md) untuk laporan teknis lengkap, hasil uji positif/negatif, dan batasan yang tersisa.

## 7. Fitur yang Belum Didukung di Jalur Self-Hosted Awal

- Generics, trait, closure, `enum` / pattern matching, async, FFI umum.
- Re-implementasi penuh Perify region/loan solver di dalam `.un` (pada tahap awal, validasi ownership penuh tetap dijaga oleh bootstrap Rust saat mengompilasi Stage 1).
- Cross-compilation (hanya host Android AArch64 Termux yang diuji secara langsung).
