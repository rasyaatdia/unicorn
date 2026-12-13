# Unicorn — Perify Projection Foundation Hardening

Tanggal: 2026-12-11

Status: **INTERNAL MODEL HARDENED; SOURCE PROJECTION SUPPORT STILL PARTIAL**

## Tujuan

Menutup satu risiko sebelum projection-aware Perify dipromosikan: bukti bahwa dua field Struct terpisah harus terikat pada deklarasi Struct induk yang benar. Nomor field `2` dan `3` tidak memiliki arti global; pasangan yang sama dapat muncul pada beberapa tingkat nested Struct dengan layout berbeda.

## Perubahan

- `LayoutFacts` kini menyimpan bukti disjointness dengan key `(Place parent, left_field, right_field)`; `Place parent` memuat root `BindingId` dan seluruh projection prefix.
- `overlap()` hanya memakai bukti untuk pasangan field yang berbeda tepat di bawah parent path yang sama.
- Independent `RefLayout` oracle diperluas dengan parent projection path dan tetap membandingkan hasilnya dengan production `Place::overlap`.
- Regression tests menguji proof pada satu nested parent tidak bocor ke nested sibling yang memakai indeks field sama, serta root proof tidak berlaku bagi Struct bersarang.
- AST integration tests ditambah untuk memastikan field write tetap konflik dengan shared borrow pada root agregat, dan partial field move tetap ditolak dengan `VUE-PERIFY-003`. Strict-HIR sudah punya pasangan pengujian untuk kedua kondisi tersebut.
- Dua fixture Struct ABI negatif diselaraskan dengan hasil Termux: nama fungsi `salah` diganti menjadi `kembalikan_data`, karena `salah` adalah token keyword/boolean dan bukan identifier fungsi.

## Batas yang tidak berubah

Perubahan ini **tidak** mengaktifkan projection-aware source CFG. AST/HIR Perify masih mereduksi read/write field menjadi akses pada binding root. Borrow field, sibling-field loan yang independen, partial field move, dan aggregate cleanup tetap belum tersedia. `vlih` atas field harus tetap ditolak secara eksplisit.

## Verifikasi

Termux Android/AArch64 pada 2026-12-11 telah melaporkan sebelum regression tambahan dalam patch ini:

- AST Struct integration: 4/4 PASS.
- strict-HIR Struct integration: 17/17 PASS.
- Workspace default: 165/165 PASS.
- Clippy workspace dengan `-D warnings`: PASS.

Patch ini menambah empat tes yang belum dijalankan: dua tes AST source-level dan dua tes internal Place/oracle. Perubahan baru pada `LayoutFacts`/oracle dan tes baru belum diverifikasi Cargo karena `cargo`, `rustc`, dan `rustfmt` tidak tersedia pada lingkungan penyusunan patch. Jalankan quality gates di bawah pada Termux setelah menerapkan patch:

```sh
cargo fmt --all
cargo fmt --all -- --check
cargo test -p vie-compiler perify::place::tests::
cargo test -p vie-compiler perify::loan_oracle::
cargo test --workspace
cargo test --workspace --no-default-features --features strict-hir
cargo clippy --workspace --all-targets -- -D warnings
```

Jangan tandai projection-aware Perify sebagai VERIFIED berdasarkan tes model internal ini. Tahap source-level berikutnya tetap harus menambahkan path extraction AST/HIR, place-aware CFG access events, layout proof generation dari tipe Struct, lalu differential + mutation + native tests.
