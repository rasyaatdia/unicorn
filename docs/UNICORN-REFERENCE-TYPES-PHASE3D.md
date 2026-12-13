# Unicorn Phase 3D — Struct Reference Fields

**Status: PARTIAL.** Reference field langsung di local Struct kini dapat menyimpan satu shared atau exclusive borrow, dipakai untuk read/write owner, dipindahkan bersama Struct, serta dianalisis Perify dan dikompilasi native lewat AST dan strict-HIR. Multi-field, nested Struct, dan origin lain selain borrow langsung masih ditolak.

## Sintaks

Deklarasi menggunakan tipe reference Phase 3C.2 dan initializer Struct yang sudah ada:

```unicorn
struktur PapanBersama {
    acuan: rujukan<i32>,
}

struktur PapanEksklusif {
    acuan: rujukan_eksklusif<i32>,
}

fungsi utama() hasil void {
    ubah pemilik = 41
    jika benar {
        buat papan: PapanBersama = PapanBersama { acuan: vpin pemilik }
        vout(*papan.acuan)
    } jika tidak {}
    jika benar {
        ubah papan: PapanEksklusif = PapanEksklusif { acuan: vpinm pemilik }
        vout(*papan.acuan)
        ubah pindah: PapanEksklusif = vlih papan
        pindah.acuan = 42
    } jika tidak {}
    vout(pemilik)
}
```

Assignment ke exclusive reference field menulis melalui pointer ke owner, sesuai perilaku assignment pada exclusive reference binding. Assignment melalui shared reference field ditolak. Formatter mempertahankan tipe field reference dalam bentuk kanonis; parser/formatter round-trip diuji.

## Tipe, origin, dan batas escape

Struct field memakai `Type::Reference { kind, referent, region }`. Region field pada deklarasi adalah bentuk tipe; region konkret diberikan ketika initializer field menyimpan borrow. HIR mempertahankan borrow expression dan region/loan id yang dibuat untuk initializer. HIR verifier memeriksa kind/referent, origin harus berupa binding atau field projection, region/loan id berurutan, dan constructor hanya boleh memuat satu reference field dalam subset ini.

Origin implementasi saat ini harus borrow langsung dari owner place dengan `vpin` atau `vpinm`. Nilai temporary, reference alias yang sudah ada, hasil call, maupun origin yang tidak dapat dibuktikan ditolak. Fungsi tidak boleh menerima atau mengembalikan Struct yang menyimpan reference, agar pointer tidak lolos dari lifetime lokalnya. Referent `void` dan nested reference ditolak. Nested Struct dengan reference field dan Struct ber-reference lintas batas fungsi juga ditolak.

## Ownership dan Perify

Perify mengaitkan reference field dengan loan pada owner asli, sementara binding Struct menjadi borrower yang menjaga lifetime. Owner shared tidak dapat ditulis/dipindahkan selama Struct hidup; owner exclusive tidak dapat dibaca/ditulis/dipindahkan secara langsung. Penggunaan dan assignment field reference diperiksa sebagai akses melalui borrower. Loan berakhir ketika Struct keluar dari scope.

Memindahkan Struct memindahkan alias reference tanpa membuat salinan owner. Binding hasil move membawa loan yang sama; borrower lama dianggap moved. Lifetime konservatif tetap mengikuti scope. CFG yang ada menangani nested scope, branch, loop, dan shadowing untuk satu loan per instance.

Strict-HIR melakukan lowering, verifikasi, Perify dan codegen langsung dari HIR, tanpa AST semantic analyzer atau AST CFG builder. Default compiler tidak berubah.

## Native executable

[`contoh/rujukan_struct.un`](../contoh/rujukan_struct.un) dibangun sebagai executable dari source oleh backend AST dan strict-HIR. Program membaca owner lewat shared field, membaca dan menulis lewat exclusive field, memindahkan Struct yang menyimpan exclusive field, lalu membaca owner asli. Kedua executable menghasilkan:

```text
41
41
42
```

Test compiler menjalankan file yang sama melalui AST native dan strict-HIR native; AST/HIR Perify shadow comparison tidak menemukan mismatch.

## Tests

Positive coverage: parser dan formatter round-trip; shared read; exclusive read/write; owner asli teralias; move Struct; release loan setelah nested scope; AST/strict-HIR native execution.

Negative coverage: owner write saat shared loan hidup; owner read saat exclusive loan hidup; owner move saat loan aktif; tipe referent salah; kind salah; borrow dari temporary; Struct reference escape melalui result; lebih dari satu reference field; nested Struct yang berisi reference. Unsupported cases gagal sebelum codegen dengan diagnostic `VUE-REF-022` sampai `VUE-REF-025`.

## Perbaikan Regresi & Soundness

Setelah audit lanjutan pada working tree Phase 3D, beberapa celah dan regresi diperbaiki tanpa mengubah default compiler atau grammar publik:

- **Regresi pipeline (`VUE-REF-001`)**: Test `reference_signature_and_struct_storage_are_rejected_before_codegen` masih mengharapkan kode placeholder Phase 3A `VUE-REF-001` untuk struct field reference. Karena single direct reference field pada local Struct kini didukung, test diperbarui untuk memverifikasi batas Phase 3D (`VUE-REF-021` untuk nested reference field dan `VUE-REF-025` untuk struct ber-reference pada signature fungsi).
- **Regresi test formatter `vie-syntax`**: Test `struct_reference_field_type_roundtrips_through_formatter` memanggil `format(&parsed)` yang tidak ada dan membandingkan `StructField` termasuk `Span` sebelum/sesudah formatting. Diperbaiki ke `format_program(&parsed)` serta perbandingan nama, tipe, dan idempotensi format.
- **Soundness assignment ulang & konstruksi di luar `let`**: `Expr::Struct` / `HirExprKind::Construct` pada `lower_expr` Perify sebelumnya melewati `Borrow`, sehingga konstruksi di luar `let` (mis. `vout(*S { r: vpin x }.r)` atau statement ekspresi) tidak membentuk loan. Selain itu, assignment ulang `s = ...` ke Struct yang menyimpan reference (`s = S { r: vpin y }` atau `s1 = vlih s2`) belum memperbarui `borrower_loans`. Keduanya kini ditutup konsisten di AST (`lib.rs`), HIR lowering/verifier (`hir.rs`), dan Perify AST/HIR (`perify.rs`, `perify/hir.rs`) dengan `VUE-LOAN-002` dan `VUE-REF-022`. HIR verifier juga langsung memeriksa `VUE-REF-025` pada signature fungsi HIR.
- **Clippy cleanliness**: Menghapus borrow berlebih pada `self.resolve(name, *span)` di `crates/vie-compiler/src/perify.rs`.

## Validasi

Semua validasi akhir dijalankan setelah edit terakhir dan lulus:

- `cargo test -p vie-compiler --test pipeline`: **60 passed; 0 failed**.
- `cargo test -p vie-compiler --no-default-features --features strict-hir --test hir_production_no_ast`: **50 passed; 0 failed** (termasuk native strict-HIR `contoh/rujukan_struct.un`).
- `cargo test --workspace`: **lulus seluruh crate workspace** (`uis` 9, `vie` CLI 11, `vie_build` 5, `vie_compiler` unit 88 + `ast_struct_codegen` + `pipeline` 60, `vie_package` 9, `vie_runtime` 5, `vie_stdlib` 1, `vie_syntax` 26).
- `cargo fmt --all -- --check`: **lulus (exit code 0)**.
- `cargo clippy --workspace --all-targets -- -D warnings`: **lulus tanpa warning (exit code 0)**.

## Batasan

Implementasi hanya mendukung satu reference field langsung per Struct instance. Dua field yang masing-masing menyimpan loan terpisah belum direpresentasikan independen oleh holder metadata Perify dan karena itu ditolak, termasuk dua projection disjoint. Nested Struct, Struct reference pada signature fungsi, inisialisasi dari parameter/alias/result call, branch-dependent origin, serta full lifetime inference belum didukung. Dengan batas tersebut, fase ini **PARTIAL**, bukan PASS terhadap seluruh cakupan yang diminta.
