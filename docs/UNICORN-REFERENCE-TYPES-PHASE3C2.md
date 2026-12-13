# Unicorn Reference Types — Phase 3C.2

Status: **PASS** untuk cakupan reference yang saat ini didukung.

## Sintaks publik

- `rujukan<T>` menyatakan reference bersama.
- `rujukan_eksklusif<T>` menyatakan reference eksklusif.
- Dereference memakai `*nama`.
- Parameter fungsi memakai deklarasi tipe yang sama seperti tipe binding.
- Return reference menyatakan origin secara eksplisit dengan `rujukan_dari<nama_parameter, T>` atau `rujukan_eksklusif_dari<nama_parameter, T>`. Parser juga menerima bentuk singkat jika hanya ada satu parameter reference yang cocok; formatter selalu mengeluarkan bentuk eksplisit kanonis.
- Borrow dibuat memakai sintaks yang sudah tersedia: `vpin pemilik` atau `vpinm pemilik`.

Tidak ada perubahan pada API `vout`, `vin`, `verr`, `vfout`, `vfin`, atau `vferr`, dan tidak ada perubahan default pipeline compiler.

## Parser dan formatter

Lexer yang ada sudah menyediakan identifier, tanda `<`/`>`, koma, dan `*`, sehingga tidak diperlukan token baru. Parser membuat tipe reference, region untuk parameter, origin return berdasarkan nama parameter, dan ekspresi dereference. Parser menolak delimiter/type/origin yang tidak lengkap atau tidak valid dengan posisi sumber dan alasan. Formatter mencetak tipe reference dan result origin dalam satu bentuk kanonis. Tes round-trip menjalankan parse → format → parse dan memeriksa format ulang idempoten.

Perbaikan kecil pada parsing `jika tidak` juga memastikan dua statement `jika` berturutan tidak salah dibaca sebagai satu cabang else.

## Integrasi semantik, HIR, dan Perify

Sintaks publik diteruskan ke AST semantic analysis dan resolver origin Phase 3C.1. Resolver hanya menerima return yang langsung menunjuk satu parameter reference yang cocok; jenis shared/exclusive dan tipe referent harus sama. Return dari local owner, parameter non-reference, parameter dengan kind/type lain, atau origin yang tak dapat dibuktikan ditolak.

HIR membawa region/provenance reference dan verifier memeriksa origin return serta jenis/tipe referent. Jalur strict-HIR menjalankan validasi dan Perify berbasis HIR tanpa AST semantic analyzer maupun pembangun CFG Perify AST. Tes strict juga memastikan tidak ada fungsi AST tertinggal pada hasil kompilasi (`module.functions.is_empty()`). HIR tetap opt-in.

Perify mempertahankan hubungan loan dari argumen ke parameter fungsi, dari hasil return ke binding pemanggil, dan sepanjang nested calls. Borrow returned alias tetap konservatif hidup sampai binding keluar dari scope. Karena itu owner tidak dapat diakses secara konflik atau dipindahkan selagi loan aktif; setelah scope binding berakhir owner dapat digunakan kembali.

## Native codegen dan bukti source-to-native

ABI native meneruskan reference sebagai pointer, termasuk nilai return reference. Pemanggilan yang mengembalikan reference mempertahankan alamat owner dan tidak membuat salinan nilai referent. Contoh publik yang dikompilasi dari [`contoh/rujukan.un`](../contoh/rujukan.un) meliputi:

- fungsi shared-reference membaca owner; output awal `41` menunjukkan nilai tidak berubah;
- fungsi exclusive-reference menulis melalui parameter;
- fungsi mengembalikan parameter exclusive, caller menyimpannya, lalu menulis melalui returned binding;
- nested return dan penerusan reference melalui beberapa fungsi.

Perintah CLI yang dijalankan menghasilkan executable native AST dan strict-HIR. Keduanya menghasilkan:

```text
41
43
```

Source yang sama juga diformat lalu dikompilasi dan dijalankan; outputnya sama.

## Pengujian

Positive coverage meliputi shared/exclusive reference, parameter reference, return dari parameter yang cocok, origin return yang eksplisit/inferable tanpa ambiguitas, dereference, nested calls, alias owner, round-trip formatter, dan executable kedua backend.

Negative coverage mencakup write melalui shared reference, mismatch kind (shared ke exclusive), origin return yang salah/tidak ada, type/referent mismatch, borrow owner lokal saat dikembalikan, konflik akses/move selama loan aktif, serta penggunaan reference di luar scope melalui regression tests semantic/Perify Phase 3C.1 dan tes source pipeline.

Hasil validasi:

- `cargo test -p vie-syntax`: lulus, 25 tes.
- `cargo test -p vie-compiler --test pipeline -- --nocapture`: lulus, 57 tes.
- `cargo test -p vie-compiler --test ast_struct_codegen -- --nocapture`: lulus, 20 tes.
- `cargo test -p vie-compiler --no-default-features --features strict-hir --test hir_production_no_ast -- --nocapture`: lulus, 48 tes.
- `cargo test -p vie-compiler perify:: -- --nocapture`: lulus, 50 tes.
- `cargo test -p vie-compiler reference:: -- --nocapture`: lulus, 11 tes.
- `cargo test --workspace`: lulus.
- `cargo fmt --all -- --check`: lulus.
- `cargo clippy --workspace --all-targets -- -D warnings`: lulus.

## Batasan

Return yang didukung harus langsung berasal dari tepat satu parameter reference dan semua jalur return harus mempertahankan origin tersebut. Reference dari local owner, reference field/Struct, penyimpanan reference di Struct, beberapa origin return, dan inferensi lifetime penuh belum didukung. Lifetime loan konservatif sampai akhir scope. API dan grammar publik selain sintaks reference tidak diubah.
