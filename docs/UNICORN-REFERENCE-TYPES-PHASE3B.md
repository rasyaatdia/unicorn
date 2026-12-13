# Unicorn Phase 3B — Function-Boundary References & Region Constraints

**Status: PARTIAL.** Reference parameter kini bekerja pada pipeline AST dan strict-HIR untuk subset internal yang tidak dapat escape: parameter shared/exclusive, pemanggilan synchronous, pem-forward-an ke call bertingkat, dan native pointer alias ke local/field owner. Public grammar belum menerima reference type, return reference dan reference field tetap ditolak. Region signature masih representasi internal, bukan lifetime syntax/inference penuh.

## 1. Baseline dan perlindungan source

Laporan [Phase 3A](UNICORN-REFERENCE-TYPES-PHASE3A.md) dibaca sebelum perubahan. Phase 3A telah menyediakan `Type::Reference { kind, referent, region }`, dereference lokal, `RegionSolver`, dan native local aliasing; parameter/return reference masih ditolak. Working tree awal sudah kotor dengan banyak file/direktori modified atau untracked dari pekerjaan compiler, Phase 2.1, runtime, package/toolchain, recovery dan dokumentasi. Tidak dilakukan reset, clean, checkout paksa, atau stash. Semua artefak awal tetap ada.

## 2. Parameter reference type dan region

Function signature AST dan HIR sekarang menerima internal `Type::Reference` untuk parameter dengan batas berikut:

- `kind` harus sama persis (shared tidak otomatis berubah menjadi exclusive atau sebaliknya).
- Referent type invariant dan harus cocok.
- Signature parameter memakai `RegionId` dari namespace internal reserved (`>= 0x8000_0000`); loan lokal tetap mendapat region dari `LoanId` rendah.
- ID region parameter dalam satu function harus unik.
- Referent `void`, reference bertingkat, dan tipe Struct tak dikenal ditolak.
- Reference sebagai return dan field Struct tetap ditolak.

Region parameter adalah **call-scoped origin**. Karena function synchronous dan reference tidak bisa dikembalikan/disimpan dalam Struct, pointer hanya dapat digunakan selama pemanggilan callee. Forwarding parameter ke nested function mempertahankan region call tersebut. Tidak ada elision atau full lifetime inference.

Origin aktual tetap loan milik caller: region lokal reference menunjuk borrower loan yang dibuat Perify dari `Place`. Perify caller memeriksa overlap, owner move, use-after-`vakh`, branch, loop dan cleanup. Type checker/verifier mencocokkan jenis serta referent saat call. Callee hanya mendapat capability pointer bertipe; shared write dilarang, exclusive write diizinkan. Dua argumen dengan origin loan sama ditolak jika salah satunya exclusive. Dua origin berbeda tetap bergantung pada Perify caller untuk membuktikan disjointness.

Penerimaan saat ini dibatasi pada argumen yang merupakan binding reference tervalidasi (`Expr::Name`/HIR `Local`). Borrow temporary langsung dan move reference sebagai argumen ditolak karena lowering transfer loan temporer belum tersedia. Ini mencegah pointer dikirim tanpa loan origin yang bertahan selama call.

## 3. AST dan strict-HIR

AST checker memvalidasi signature parameter dan argument sebelum lowering. HIR verifier mengulang pemeriksaan kind/referent, wilayah signature, region identity, dan alias argumen langsung dari HIR. Strict-HIR tetap membangun CFG dari HIR, menjalankan Perify HIR, dan menghasilkan LLVM dari HIR; tidak memanggil AST semantic analyzer atau AST CFG builder.

Test differential memastikan keputusan `perify_shadow` AST/HIR cocok untuk kasus call/loan terkait. Tes strict-HIR memodifikasi fixture HIR melalui input program internal dan memastikan output compiler tidak memiliki AST functions. HIR tidak dipromosikan menjadi default.

## 4. Native ABI dan executable evidence

Reference parameter menggunakan ABI native `ptr` LLVM. Parameter adalah alamat owner/field, bukan salinan nilai. Type/reference semantics diperiksa sebelum LLVM; pointer tidak menjadi bukti lifetime. Layout Struct tidak berubah.

Executable native membuktikan:

- Exclusive reference local dikirim ke function, callee membaca nilai awal `41`, menulis `42`, dan owner caller membaca kembali `42` setelah loan berakhir. AST dan HIR backend menghasilkan `41\n42\n`.
- strict-HIR menjalankan skenario yang sama dengan HIR saja dan menghasilkan `41\n42\n`.
- Dua exclusive reference ke sibling field dikirim bersama; callee mengubah keduanya dan owner membaca `12\n34\n`, pada AST, HIR, dan strict-HIR.
- Shared reference parameter dapat membaca nilai; write melalui shared parameter ditolak.
- Forwarding exclusive reference melalui dua lapis call mempertahankan alias owner.

## 5. Projection, access, CFG dan invalidation

Caller Perify menggunakan projection-aware loan yang sudah ada. Positive test menunjukkan sibling field disjoint dapat diteruskan bersamaan. Existing same-field loan solver menolak overlap; test parameter juga menolak satu exclusive origin dikirim ke dua parameter. Owner move ketika loan aktif ditolak. `vakh` mengakhiri loan lokal; dereference sesudahnya ditolak oleh Perify.

Test AST/HIR memanggil fungsi dari branch dan loop, termasuk shadowing nama lokal. CFG Perify mempertahankan state loan lintas cabang/loop dan tidak menghilangkan loan hanya karena ada call. Parameter ref tidak dapat disimpan/return sehingga tidak dapat outlive invocation. Reference scope child/reborrow formal lintas call belum ada; forwarding ref sendiri bukan pembentukan child loan baru.

## 6. Diagnostics

- `VUE-REF-015`: region parameter tidak berada di namespace signature yang disediakan, referent void, atau reference bertingkat.
- `VUE-REF-016`: origin loan yang sama dikirim ke argumen yang berpotensi konflik exclusive.
- `VUE-TYPE-011` / `VUE-HIR-022`: kind atau referent argument reference tidak cocok dengan signature.
- `VUE-REF-011`: write melalui shared reference.
- Diagnostic Perify loan yang sudah ada tetap dipakai untuk moved owner, overlap dan penggunaan setelah loan berakhir.
- `VUE-REF-003` tetap menolak return reference; `VUE-REF-001` menolak penyimpanan reference pada field Struct.

## 7. Regression dan oracle

Pipeline AST berisi **49 tests** dan strict-HIR no-AST berisi **44 tests** setelah Phase 3B. Test baru mencakup shared/exclusive parameter, native dereference/write, kind/referent mismatch, duplicate exclusive alias, nested call, sibling field native alias, move owner, serta branch/loop/shadow scope. Region unit tests sekarang **10**.

Oracle type parameter terpisah menguji kombinasi kind × referent (**4 ACCEPT, 12 REJECT**) menggunakan aturan spesifikasi sederhana yang independen dari helper production. Oracle alias origin menguji empat kasus (**2 ACCEPT, 2 REJECT**). Region tests juga memiliki oracle rantai parent/outlives dan CFG may/must merge. Perify ownership oracle existing tetap **340 kasus: 60 ACCEPT, 280 REJECT, tanpa mismatch**; jumlah itu bukan oracle function-reference end-to-end.

Mutation harness yang tersedia menargetkan projection, Perify cleanup/reborrow dan HIR cleanup, bukan signature parameter, region instantiation, atau argument alias helper. Mutation Phase 3B tidak dijalankan. Hasil: **KILLED belum diukur; SURVIVED belum diukur; INVALID belum diukur; tidak ada mutant Phase 3B yang diklasifikasikan.** Hasil mutation Phase 2.1 tidak dihitung ulang untuk milestone ini.

## 8. File yang disentuh pada Phase 3B

- `crates/vie-compiler/src/lib.rs` — validasi parameter reference dan argument AST, kind/referent invariance, alias origin guard.
- `crates/vie-compiler/src/hir.rs` — HIR signature/verifier checks, parameter regions, reference argument validation dan alias guard.
- `crates/vie-compiler/src/reference.rs` — shared reference-parameter compatibility/alias rules serta independent matrix oracle tests.
- `crates/vie-compiler/tests/pipeline.rs` — AST/HIR semantic parity, invalid cases, native call, sibling projection, nested call dan CFG tests.
- `crates/vie-compiler/tests/hir_production_no_ast.rs` — strict-HIR native call, sibling projection dan adversarial checks.
- `docs/UNICORN-REFERENCE-TYPES-PHASE3B.md` — laporan ini.

LLVM lowering yang sudah tersedia di Phase 3A/2.1 menerima `Type::Reference` sebagai pointer dan call generator memakai tipe parameter signature. Mengaktifkan tipe parameter pada verifier/pipeline membuat ABI pointer benar-benar digunakan; tidak ada perubahan layout/runtime.

## 9. Validasi aktual

Semua perintah di bawah dijalankan pada source final Phase 3B dan lulus:

| Perintah | Hasil |
|---|---|
| `cargo fmt --all -- --check` | exit 0 |
| `cargo test -p vie-compiler perify:: -- --nocapture` | 50 passed; oracle 340 (60 ACCEPT, 280 REJECT), 0 mismatch |
| `cargo test -p vie-compiler reference:: -- --nocapture` | 10 passed |
| `cargo test -p vie-compiler --test pipeline -- --nocapture` | 49 passed; AST/HIR pipeline termasuk native executable baru |
| `cargo test -p vie-compiler --test ast_struct_codegen -- --nocapture` | 20 passed |
| `cargo test -p vie-compiler --no-default-features --features strict-hir --test hir_production_no_ast -- --nocapture` | 44 passed, termasuk executable parameter references |
| `cargo test -p vie-compiler --test pipeline -- --nocapture` | 48 passed, termasuk executable AST dan HIR parameter references |
| `cargo test --workspace` | exit 0 |
| `cargo test --workspace --no-default-features --features strict-hir` | exit 0 |
| `cargo clippy --workspace --all-targets -- -D warnings` | exit 0 |

Executable native tests membangun dan menjalankan binary; bukan hanya memeriksa LLVM IR.

## 10. Batasan dan risiko

- Grammar publik tetap tidak dapat menulis reference type atau dereference; tests membangun tipe melalui AST internal, bukan sintaks `.un` baru.
- Signature reference region masih namespace ID internal, belum deklarasi lifetime bernama atau relasi outlives generik.
- Hanya parameter call-scoped non-escaping didukung. Return reference, Struct field reference, aggregate storage, generic/collection reference dan async/callback escape tetap ditolak/tidak tersedia.
- Direct borrow temporary sebagai argumen, move reference sebagai argumen, local reborrow dari parameter, dan nested reference tidak didukung.
- Caller Perify membuktikan origin/alias sebelum call; ABI pointer sendiri tidak dapat melindungi pemanggilan dari native code eksternal yang melanggar contract. Belum ada FFI contract untuk reference parameter.
- Tidak ada mutation score Phase 3B.

**Keputusan: PARTIAL.** Function-boundary reference parameter berfungsi secara semantic dan native pada subset internal non-escaping; AST dan strict-HIR lulus parity serta executable tests. PASS belum tepat karena public syntax belum disahkan, region model belum full, dan external ABI/reference escape belum ditutup oleh kontrak lintas bahasa.
