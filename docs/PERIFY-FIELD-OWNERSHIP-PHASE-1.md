# Perify field-level ownership — fase 1

Tanggal: 2026-12-11  
Status: IMPLEMENTASI DISIAPKAN — menunggu verifikasi Cargo di Termux Android/AArch64.

## Cakupan

Fase ini menambahkan ownership state untuk `Place` field Struct yang sudah dipertahankan di CFG AST dan HIR. Status root binding tetap terpisah dari status projection:

- `bindings: BindingId -> StatusPindah` melacak move seluruh nilai.
- `projections: Place -> StatusPindah` melacak field/sub-Struct yang dipindahkan.
- Projection yang tidak tercatat dianggap hidup.

`Place` dan `Projection` memiliki urutan deterministik agar state projection dapat dijoin melalui `BTreeMap`/`BTreeSet` dan muncul stabil pada trace AST/HIR.

## Aturan akses

1. `vlih nilai.field` mencatat move pada projection field, bukan pada root binding.
2. Membaca atau memindahkan sibling field tetap diperbolehkan ketika jalur field-nya berbeda pada indeks field statis yang sudah divalidasi.
3. Membaca atau memindahkan field yang sama, turunannya, parent aggregate, atau root aggregate ditolak jika bagian yang dibutuhkan sudah dipindahkan.
4. Write ke field yang dipindahkan menginisialisasi kembali field tersebut.
5. Write ke sub-Struct menghapus status moved pada projection yang berada di bawah sub-Struct itu.
6. Write ke seluruh binding menghapus status partial projection; write tersebut tidak menghidupkan kembali binding yang telah dipindahkan secara keseluruhan.
7. Join cabang memperlakukan projection yang tidak tercatat pada predecessor sebagai `Hidup`; move pada sebagian cabang menjadi `MungkinDipindah`.
8. Dynamic index, dereference, dan projection yang tidak dapat dibuktikan hubungannya tetap konservatif.

Diagnostic baru untuk penggunaan projection yang sudah/ sebagian dipindahkan adalah `VUE-PERIFY-005`. Move seluruh binding tetap menggunakan diagnostic root yang sudah ada.

## Batasan yang tetap berlaku

- Borrowing masih dibuat terhadap root binding; borrow langsung `obj.field` belum didukung.
- Disjoint-field loan dan reborrow pada projection belum diaktifkan.
- Cleanup/drop per-field belum tersedia; saat ini belum ada kontrak destructor Struct.
- Array index, tuple source types, dynamic index, dereference, pointer provenance, dan field ownership untuk tipe agregat lain belum dibuka oleh fase ini.
- HIR tetap diverifikasi dalam strict-HIR; fase ini tidak mempromosikan HIR atau menghapus jalur AST default.

## Regresi yang ditambahkan

- Move satu field, baca sibling, reinisialisasi field, lalu baca field yang dipulihkan.
- Nested move `paket.titik.x`, sibling read dan reinitialization di HIR.
- Pemakaian keseluruhan Struct ditolak selama masih ada field yang dipindahkan.
- Join cabang mempertahankan `MungkinDipindah` pada projection yang tepat, bukan pada semua sibling.
- Trace AST/HIR dibandingkan untuk keputusan dan state projection.

## Gate yang wajib dijalankan pada checkout Termux

```bash
cargo fmt --all
cargo fmt --all -- --check
cargo test -p vie-compiler projected_move_ -- --nocapture
cargo test -p vie-compiler --test ast_struct_codegen -- --nocapture
cargo test -p vie-compiler --no-default-features --features strict-hir --test hir_production_no_ast -- --nocapture
cargo test --workspace
cargo test --workspace --no-default-features --features strict-hir
cargo clippy --workspace --all-targets -- -D warnings
```

Tidak ada hasil Cargo yang diklaim dari lingkungan penyusunan patch ini karena `cargo`/`rustc` tidak tersedia di lingkungan tersebut. Status baru berubah menjadi VERIFIED hanya setelah seluruh gate tersebut lulus pada checkout aktual.
