# Laporan Stage 2 Self-Compilation Unicorn

Dokumen ini mencatat arsitektur, perbaikan, hasil pengujian, dan bukti bootstrap berulang (**Stage 1 -> Stage 2 -> Stage 3**) untuk compiler Unicorn self-hosted di host **Android AArch64 (Termux)**. Bootstrap dasar tersebut terbukti; ini bukan self-hosting penuh. CLI produksi `vie` dan jalur compiler normal masih Rust, dan Stage 1 masih dibuat oleh bootstrap Rust.

## 1. Arsitektur Compiler Self-Hosted (`compiler/src/`)

Compiler `unicorn_self` di `compiler/src/` terdiri dari 6 modul yang dikompilasi melalui `masukan <...>`:

| Modul | Peran |
| :--- | :--- |
| `compiler/src/main.un` | Entry point `utama()`: membaca argumen CLI (`varg_jumlah`, `varg`), memanggil `load_module_rec`, menghasilkan LLVM IR via `cg_program`, menulis `.ll` dengan `vfout`, dan menautkan executable native melalui `vexec("clang -x ir ...")`. |
| `compiler/src/loader.un` | Resolusi modul rekursif `load_module_rec`: normalisasi path (`path_normalize`, `path_join`, `path_dirname`), pemetaan `masukan <a.b>` atau `masukan <"../path.un">`, pencegahan import berulang (`visited`), dan deteksi siklus import (`visiting` berbasis `visit_slot`). |
| `compiler/src/lexer.un` | Lexer `lex_semua_file` / `lex_semua`: menghasilkan `LexResult` (`kinds`, `texts`, `lines`, `err_count`) serta melaporkan kesalahan karakter tidak dikenal beserta `file_path:baris:`. |
| `compiler/src/parser.un` | Parser recursive-descent `parse_file_into`: menggabungkan deklarasi `struktur` dan `fungsi` dari seluruh modul ke satu arena `Ast`, mendukung konstruksi `struktur`, akses field berantai (`a.b.c`), dan mutasi field (`a.b.c = val`). |
| `compiler/src/runtime_ir.un` | Kontrak signature builtins (`cg_builtin_ret_ty`, `cg_builtin_is_argv`) dan emisi `RUNTIME_PREAMBLE` LLVM IR (`cg_emit_runtime_preamble`) untuk `vfin`, `vfout`, `vferr`, `vin`, `vexec`, `varg_jumlah`, `varg`, `teks_*`, `i32_ke_teks`, `teks_ke_i32`, `byte_ke_teks`, `daftar_i32_*`, dan `daftar_teks_*`. |
| `compiler/src/codegen.un` | Emitter LLVM IR `cg_program`: memancarkan `%struct.<Nama> = type { ... }`, `insertvalue`/`extractvalue` untuk konstruksi/akses struct, `getelementptr inbounds` untuk mutasi nested struct, `@.fmt_i32`/`@.fmt_i64`/`@.fmt_s` untuk `vout`/`verr`, dan `@main(i32 %argc, ptr %argv)` bila `varg*` dipakai. |

## 2. Perbaikan Utama pada Tahap Stage 2

1. **Perbaikan Slot `visiting` pada Diamond Dependency (`compiler/src/loader.un`)**:
   Sebelumnya penghapusan entri `visiting` selalu menimpa indeks terakhir (`vn - 1`), sehingga pada graf diamond (`A -> B -> C` dan `A -> D -> B`) entri `B` tertinggal di `visiting` dan memicu false-positive siklus import. Kini setiap pemanggilan menyimpan `visit_slot = daftar_teks_panjang(visiting)` sebelum rekursi dan membersihkan tepat di `visit_slot`.
2. **Pelacakan Error Lexer dengan Konteks File (`compiler/src/lexer.un`, `compiler/src/loader.un`)**:
   `LexResult` kini menyimpan `err_count`, dan `lex_semua_file(src, norm)` menyertakan `file_path:baris:` serta menghentikan kompilasi saat ditemukan karakter ilegal.
3. **Dukungan Output `i64`/`karakter` dan Fallback Return Struct (`compiler/src/codegen.un`)**:
   Menambahkan format `@.fmt_i64` untuk `i64` serta penanganan `karakter` (`ty == 6`) pada `vout`/`verr`, dan `zeroinitializer` untuk fallback return bertipe `struktur`.

## 3. Dukungan Fitur & Runtime Builtins

- **Resolusi Modul Rekursif**: `masukan <modul>`, `masukan <sub.modul>`, dan `masukan <"../relatif.un">` dengan resolusi relatif terhadap modul pemanggil, deduplikasi `visited`, dan deteksi siklus `visiting`.
- **Struct**: Deklarasi `struktur`, tipe field skalar/`teks`/nested `struktur`, konstruksi `Nama { ... }`, akses field berantai (`k.asal.x`), mutasi field langsung (`k.asal.x = ...`, `k.label = ...`), dan pelewatan struct ke/dari fungsi.
- **Runtime Builtins**: `vfin`, `vfout`, `vferr`, `vin`, `varg_jumlah`, `varg`, `vexec`, `teks_panjang`, `teks_byte`, `teks_sama`, `teks_gabung`, `teks_potong`, `i32_ke_teks`, `teks_ke_i32`, `byte_ke_teks`, `daftar_i32_*`, `daftar_teks_*` (termasuk `daftar_teks_gabung`).
- **Kompatibilitas & Arsitektur**: Bootstrap Rust (`vie`) tetap dipertahankan; AST tetap jalur produksi default; strict-HIR tetap independen; Perify tetap menjaga ownership, borrowing, lifetime, dan struct provenance pada kompilasi Stage 1.

## 4. Bukti Bootstrap Berulang (Stage 1 -> Stage 2 -> Stage 3)

Contoh CLI Stage 2/3 wajib menyertakan target triple, data layout, dan output. Untuk reproduksi segar, gunakan direktori/output baru dan ambil nilai target dari `vie target`; berikut nilai host Android AArch64 yang digunakan:

```bash
set -eu
TARGET='aarch64-unknown-linux-android24'
LAYOUT='e-m:e-p270:32:32-p271:32:32-p272:64:64-i8:8:32-i16:16:32-i64:64-i128:128-n32:64-S128-Fn32'
S1=target/unicorn-bootstrap-20261213-stage1
S2=target/unicorn-bootstrap-20261213-stage2
S3=target/unicorn-bootstrap-20261213-stage3
test ! -e "$S1" && test ! -e "$S2" && test ! -e "$S3"
test ! -e "$S2.ll" && test ! -e "$S3.ll"
cargo run -p vie -- build compiler -o "$S1"
test -x "$S1"
"$S1" compiler/src/main.un --target "$TARGET" --data-layout "$LAYOUT" -o "$S2"
test -x "$S2" && test -s "$S2.ll"
"$S2" compiler/src/main.un --target "$TARGET" --data-layout "$LAYOUT" -o "$S3"
test -x "$S3" && test -s "$S3.ll"
cmp "$S2.ll" "$S3.ll"
sha256sum "$S2.ll" "$S3.ll"
```

- Reproduksi aktual 2026-12-13: ketiga executable native terbentuk; setiap tahap diperiksa exit code-nya oleh `set -e` dan keberadaan/izin executable; IR Stage 2 dan Stage 3 berukuran **18.439 baris**, identik byte-per-byte (`cmp` exit code `0`), SHA-256 keduanya `bf723804407134bb3a0ed1e253dd7ea80680db8c84ed96c1c53127043de413b1`.
- Smoke run Stage 3 pada `compiler/tests/uji_slice.un` juga berhasil membuat dan menjalankan executable native; stdout: `120`, `30`, `Self-hosted Unicorn OK!`, `1` (exit code `0`). Output smoke memakai nama baru `target/unicorn-bootstrap-20261213-smoke`.
- Bukti ini hanya menguji bootstrap dan kesamaan IR. Ini bukan hasil `cargo test --workspace`, bukan clean-room build, dan bukan bukti bahwa CLI produksi telah bebas Rust.

Pengulangan setelah patch HIR call-result field projection pada 2026-12-13 memakai output baru `target/unicorn-hir-call-region-20261213-stage1`, `...-stage2`, dan `...-stage3`. Tahap Stage 1→2→3 masing-masing exit code 0; `cmp` exit code 0; kedua IR 18.439 baris dengan SHA-256 `bf723804407134bb3a0ed1e253dd7ea80680db8c84ed96c1c53127043de413b1`. Stage 3 membangun dan menjalankan `uji_slice.un` dengan output `120`, `30`, `Self-hosted Unicorn OK!`, `1` (exit code 0). Ini tidak mengubah status self-hosting penuh.

Pengulangan berikutnya setelah perbaikan loan subtree AssignField/holder transfer memakai output baru `target/unicorn-perify-field-replace-v7-20261213-stage1`, `...-stage2`, dan `...-stage3`. Semua tahap exit 0, `cmp` exit 0; Stage 2 dan Stage 3 masing-masing 20.395 baris dengan SHA-256 `a17475af024c069dfab9eb476412bbdbe92f14e928b7f5627f994f424ea67e45`. Stage 3 menjalankan smoke `uji_slice.un` dengan output yang sama (`120`, `30`, `Self-hosted Unicorn OK!`, `1`), exit 0. Bukti ini tidak menyatakan Perify HIR atau CLI produksi sebagai jalur self-hosted.

## 5. Hasil Pengujian Positif, Negatif, dan Parity

Hasil suite di bawah adalah hasil run yang dicatat pada snapshot sebelumnya, bukan suite yang dijalankan ulang dalam reproduksi 2026-12-13. Harness `compiler/tests/perify_diff_test.py` masih memakai invocation CLI lama tanpa `--target`/`--data-layout`; hasil lamanya dipertahankan sebagai sejarah dan belum dihitung sebagai validasi terkini.

### A. Suite Regresi Native Self-Hosted (Dijalankan pada `unicorn-stage2` dan `unicorn-stage3`)
- `compiler/tests/uji_slice.un`: lulus (`120`, `30`, `Self-hosted Unicorn OK!`, `1`).
- `compiler/tests/stage2_imports/main.un` (import rekursif, relatif `../shared.un`, diamond `sub.mid` + `sub.leaf`, duplikat `sub.mid`): lulus (`22`, `15`).
- `compiler/tests/stage2_structs.un` (struct sederhana, nested struct, field `teks`, mutasi field): lulus (`3`, `4`, `awal`, `10`, `20`, `27`, `diubah`, `15`).
- `compiler/tests/stage2_builtins.un` (`varg_jumlah`, `varg`, `teks_*`, `daftar_i32_*`, `daftar_teks_*`, `vfout`, `vferr`, `vfin`, `vexec`): lulus (`Unicorn-Stage2`, `35`, `halo unicorn`, `FILE_IO_OK`, `VEXEC_OK`).
- Parity `vie` (Rust) vs `unicorn-stage2` vs `unicorn-stage3`: output eksekusi `stage2_structs.un` dan `stage2_builtins.un` serta LLVM IR Stage 2 vs Stage 3 identik (`diff` exit code `0`).

### B. Uji Negatif (Dijalankan pada `unicorn-stage2` dan `unicorn-stage3`)
- `compiler/tests/neg/cycle_a.un` -> `Siklus import terdeteksi: compiler/tests/neg/cycle_b.un -> compiler/tests/neg/cycle_a.un` (exit code non-zero `133`).
- `compiler/tests/neg/missing_import.un` -> `Gagal membaca modul 'compiler/tests/neg/modul_tidak_ada_xyz.un' yang diimpor dari compiler/tests/neg/missing_import.un` (exit code non-zero `133`).
- `compiler/tests/neg/bad_syntax.un` -> `compiler/tests/neg/bad_syntax.un:2: Lexer: karakter tidak dikenal` (exit code non-zero `133`).

## 6. Batasan & Blocker Tersisa Pasca-Stage 2

1. **Perify & Tipe Referensi di dalam `.un`**: Pemeriksaan ownership/borrowing penuh (`rujukan<T>`, `rujukan_eksklusif<T>`, `vpin`, `vpinm`) masih dijalankan oleh bootstrap Rust pada Stage 1 dan belum diimplementasikan ulang di dalam `compiler/src/`.
2. **Fitur Bahasa Lanjutan**: `f64` kini didukung untuk literal desimal dengan eksponen, operasi aritmetika termasuk modulo, perbandingan, parameter/return fungsi, dan output native. Literal karakter Unicode tunggal beserta escape dasar juga didukung. Generics, trait, `enum`/`cocok`, dan closure masih belum tersedia; cakupan `f64` self-hosted belum menyamai seluruh perilaku numerik Rust.
3. **Target Platform**: Pengujian native hanya dilakukan di host **Android AArch64 (Termux)**; platform lain belum diuji.
