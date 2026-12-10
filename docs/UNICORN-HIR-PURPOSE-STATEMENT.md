# UNICORN HIR PURPOSE STATEMENT

## Tujuan

HIR (High-level Intermediate Representation) merupakan representasi internal utama compiler Unicorn.

HIR dirancang untuk menjadi fondasi pemrosesan semantik, Perify, optimisasi, dan code generation.

Dalam arsitektur akhir, AST bukan lagi penentu keputusan produksi setelah proses lowering ke HIR selesai.

## Peran AST

AST bertanggung jawab terhadap representasi struktur sintaksis hasil parsing.

AST tetap dapat dipertahankan sementara sebagai:

- Referensi pengujian.
- Pembanding hasil lowering.
- Alat migrasi dan validasi.
- Referensi diagnostik selama masa transisi.

AST tidak menjadi jalur produksi permanen.

## Peran HIR

HIR menjadi sumber utama untuk:

- Identitas binding dan node.
- Informasi tipe.
- Scope dan control flow.
- Ownership dan borrowing.
- Reborrow dan loan relationship.
- Place conflict.
- Cleanup.
- Perify analysis.
- Optimisasi.
- LLVM IR generation.

## Prinsip validasi

AST/HIR equivalence menguji kesetaraan hasil representasi dan analisis yang dapat dibandingkan.

Independent oracle menguji kebenaran solver berdasarkan kontrak semantik yang terdokumentasi.

Production regression menguji perilaku aktual jalur HIR.

Ketiga kategori pengujian tidak boleh disamakan.

## Kebijakan promosi

HIR hanya boleh menjadi penentu produksi setelah keenam syarat pada tabel **Syarat Promosi Terukur** terpenuhi dan diverifikasi dengan metode yang tercantum. Jika satu kriteria gagal, AST tetap menjadi penentu produksi dan HIR tetap dalam shadow mode.

## Batas Transisi

Shared solver AST/HIR hanya diizinkan sampai milestone P2.9 atau 90 hari kalender sejak dokumen ini disahkan, mana yang lebih dahulu; setelah batas itu, shared solver tidak boleh menjadi dasar klaim independensi dan harus diganti dengan solver HIR mandiri atau mekanisme validasi independen yang terdokumentasi. Jika tenggat terlewati tanpa pemenuhan batas tersebut, milestone promosi dibatalkan dan diganti dengan audit arsitektur serta validasi independensi; tenggat tidak diperpanjang otomatis.

## Syarat Promosi Terukur

| Syarat | Angka | Cara Verifikasi |
|---|---|---|
| Cakupan lowering HIR | ≥95% fitur subset produksi yang dibekukan di `VERIFICATION_CONTRACT.toml`; 100% fitur di luar subset ditolak eksplisit atau ditandai belum didukung. | Audit matriks AST/HIR dan jalankan tes lowering per fitur. |
| Independensi oracle | ≥200 differential case dan ≥18 mutant terbunuh; 0 mutant kritis berstatus `SURVIVED`, `INVALID`, atau `HARNESS_ERROR`. | Jalankan oracle independen dan mutation suite; simpan hasil per mutant dan denominator inventori. |
| AST/HIR equivalence | 0 unexplained mismatch, 0 false acceptance, 0 false rejection; setiap mismatch memiliki tracking issue, reproduksi, status, dan resolusi sebelum promosi. | Jalankan corpus dalam `VERIFICATION_CONTRACT.toml`; cocokkan setiap mismatch dengan issue dan bukti penyelesaian. |
| Cleanup dan place semantics | 100% kategori cleanup/place dalam subset produksi memiliki tes; ≥200 konfigurasi oracle gabungan ownership/place/loan. | Jalankan CFG oracle suite dan audit matriks tes terhadap kontrak verifikasi. |
| Regression dan quality gates | 100% tes workspace lulus; 0 kegagalan fmt, clippy, native regression, dan Android AArch64 smoke. | Jalankan `cargo test --workspace`, `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets`, native regression, dan smoke Android AArch64. |
| No-fallback produksi ke AST | 0 pemanggilan analisis AST dari jalur produksi HIR; strict-HIR build dan tes tanpa modul analisis AST lulus. | Jalankan pemeriksaan grep, build `strict-hir`, tes `hir_production_no_ast`, dan audit dependency/call graph pada bagian **Verifikasi No-Fallback**. |

Angka dan denominator dicatat di `VERIFICATION_CONTRACT.toml`. Perubahan subset, jumlah kasus, atau denominator mutation memerlukan revisi kontrak dan alasan audit. Jumlah tes bukan pengganti bukti semantik.

## Verifikasi No-Fallback

- **Pemeriksaan grep:** dari root workspace jalankan `grep -RInE 'AstPerify|AstCfgBuilder|ast_perify|build_ast_cfg|ast_codegen|fallback_to_ast' crates/vie-compiler/src`. Klasifikasikan dan simpan setiap hasil; referensi frontend/parser dan test reference boleh, tetapi pemanggilan dari jalur produksi HIR tidak boleh.
- **Build strict-HIR:** implementasikan Cargo feature `strict-hir` agar kompilasi menolak ketergantungan jalur produksi HIR pada solver, CFG builder, atau codegen AST. Jalankan `cargo check -p vie-compiler --no-default-features --features strict-hir` dan `cargo test -p vie-compiler --no-default-features --features strict-hir`. Build harus gagal bila fallback produksi ditemukan; deklarasi feature tanpa guard tidak memenuhi syarat.
- **Tes tanpa modul analisis AST:** pisahkan AST frontend dari modul AST Perify/reference, lalu jalankan `cargo test -p vie-compiler --no-default-features --features strict-hir --test hir_production_no_ast`. Tes harus mem-parse sumber, menurunkannya ke HIR, menjalankan Perify HIR, dan menghasilkan output native tanpa import atau pemanggilan modul analisis AST.
- **Audit dependency/call graph:** telusuri dependency graph dan call graph dari entry point produksi. Harus ada 0 edge dari Perify HIR atau HIR codegen ke modul analisis AST; simpan hasil dan daftar pengecualian frontend.

## Arah akhir

Unicorn menggunakan satu arsitektur compiler utama berbasis HIR.

AST merupakan frontend representation, bukan compiler pipeline kedua yang dipertahankan selamanya.
