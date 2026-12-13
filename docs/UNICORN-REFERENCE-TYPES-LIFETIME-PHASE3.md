# Audit dan Proposal Reference Type/Lifetime Unicorn Phase 3

**Keputusan: PARTIAL — audit dan desain selesai; fitur Phase 3 belum diimplementasikan.** Source terbaru tidak memiliki sintaks/type reference atau operasi dereference. Menambahkan pointer ABI saja akan membuat nilai yang tidak bisa diperiksa sound oleh type checker dan Perify. Grammar publik karena itu tidak diubah pada milestone ini.

## 1. Baseline Phase 2.1

Laporan [Phase 2](UNICORN-FIELD-LEVEL-BORROWING-PHASE2.md) dan [Phase 2.1](UNICORN-FIELD-LEVEL-BORROWING-PHASE2-1.md) menjadi baseline. Keduanya menyatakan status PARTIAL. Phase 2.1 membuktikan alias native untuk local borrow, termasuk field bertingkat dan reborrow, melalui executable pada jalur AST/backend dan strict-HIR. Referensi lintas fungsi, return reference, penyimpanan reference dalam Struct, serta lifetime formal tetap belum ada.

Sebelum audit ini, `git status --short` menunjukkan 59 entri kotor (30 tracked modified dan 29 untracked). Working tree sudah berisi pekerjaan compiler/runtime/toolchain, laporan Phase 2, test, patch recovery, dan artefak lainnya. Tidak ada reset, clean, checkout paksa, atau stash. Pekerjaan Phase 3 ini hanya menambahkan laporan ini; tidak ada source atau file pengguna yang ditimpa.

## 2. Audit representasi reference

| Lapisan | Source aktif | Makna saat ini |
|---|---|---|
| Parser/AST | `vie_syntax::Type` hanya `Void`, scalar, dan `Struct`; `Expr::Borrow` memuat `mutable` dan operand | Grammar type tidak menerima reference; parser tidak memiliki dereference |
| Semantic/signature | `Signature { params: Vec<Type>, result: Type }`; `Expr::Borrow` diberi tipe operand yang sama | Tidak ada referent type/kind/region dalam tipe atau signature |
| HIR | `HirExpr.ty` memakai `vie_syntax::Type`; `HirExprKind::Borrow` menyimpan kind dan operand | Loan identity ada pada deklarasi local/HIR-Perify, bukan sebagai nilai bertipe yang dapat dikirim |
| Perify/CFG | Loan menyimpan owner, borrower, projection, kind, parent, dan status; CFG memodelkan local creation/end | Identitas loan berlaku pada binding lokal. Belum ada pemetaan argument/call result ke loan lintas fungsi |
| LLVM/native | Borrow local merutekan `Storage.ptr` ke storage/GEP owner; function ABI memakai `llty(Type)` | Pointer LLVM adalah representasi alamat backend, bukan bukti reference type bahasa. Signature ABI belum punya parameter pointer reference |
| Runtime | Runtime native tidak menyimpan/mengecek loan | Tetap tidak diperlukan untuk model compile-time yang valid |

Borrow expression, pointer internal, reference type, region, dan reference lintas function boundary adalah lima hal berbeda. Phase 2.1 menyelesaikan native address aliasing untuk local loan saja. Ia tidak membuktikan bahwa nilai loan bisa di-copy, disimpan, dipassing atau dikembalikan.

## 3. Keputusan sintaks dan proposal

Grammar yang berjalan di `crates/vie-syntax/src/lib.rs` hanya memetakan nama tipe scalar atau Struct. `dokumen/SYNTAX.md` juga menyebut reference belum tersedia; tidak ditemukan grammar reference/lifetime yang telah disahkan. Sintaks publik tidak diubah dan tidak ada nama API yang diubah.

Alternatif yang perlu diputuskan melalui RFC:

| Alternatif | Bentuk ilustratif | Keuntungan | Konsekuensi |
|---|---|---|---|
| Reference + lifetime eksplisit | `ref<'a, T>` / `refm<'a, T>` | Signature dan relasi lifetime terlihat eksplisit; menghindari elision yang ambigu | Menambah grammar lifetime parameter dan aturan generic signature sejak awal |
| Reference dengan elision terbatas | `ref<T>` / `refm<T>` | Signature lebih ringkas | Compiler harus menetapkan aturan elision yang tidak ambigu; return reference memerlukan aturan relasi asal eksplisit atau pembatasan |
| Operator prefix tipe | `&'a T` / `&mut 'a T` | Dekat dengan notasi yang dikenal | `&` belum menjadi konvensi Unicorn; `mut` dan precedence type perlu RFC dan formatter |

Sebelum RFC, tidak direkomendasikan memilih salah satunya sebagai sintaks final. Sebagai proposal semantik, nama `ref` berarti shared reference dan `refm` berarti exclusive reference; nama tersebut bukan sintaks yang diterima parser dan bukan istilah ownership lama. Operasi dereference juga harus diputuskan: explicit operator memberikan aturan baca/tulis langsung yang jelas; implicit dereference lebih ringkas tetapi dapat membuat assignment, move, field projection dan pemanggilan fungsi ambigu. Keduanya belum disisipkan ke grammar.

## 4. Mengapa belum menambahkan internal type infrastructure

`Type` dipakai sekaligus sebagai AST type, HIR expression type, signature type, verifier type, dan kunci pemilihan LLVM ABI. Menambahkan satu varian `Reference` saja tidak cukup: HIR local expression, argument checking, assignment target, call lowering, loan creation/end CFG, verifier HIR, LLVM load/store, dan ABI semuanya saat ini mengasumsikan nilai expression bertipe referent langsung. Tidak ada ekspresi dereference yang dapat menyatakan kapan caller membaca referent dan kapan ia meneruskan pointer.

Membuat enum reference/lifetime terpisah yang belum dipakai oleh pipeline compiler produksi hanya menjadi model kedua yang tidak memberi jaminan kepada compiler. Menerima hidden reference parameter tanpa representasi type/signature akan membuat mismatch semantik dan ABI. Karena itu belum ada tipe hiasan atau simulator lifetime terpisah yang ditambahkan. Ini menjaga source tetap sound; pekerjaan fitur memerlukan keputusan kontrak sintaks/semantik sebelum type dapat mengalir di jalur produksi.

Fondasi target setelah keputusan sintaks:

1. HIR semantic type `Reference { kind, referent, region }`, dengan region identifier terpisah dari tipe pointee. AST lowering menghasilkannya dari borrow; HIR verifier memvalidasi ulang semua komponen tanpa AST.
2. Region constraints sebagai relasi `outlives`, provenance origin `Place` + `LoanId`, region parameter signature dan return-to-input relation. Loan dataflow CFG menentukan creation, use, end, invalidation dan merge; integer depth scope saja tidak cukup.
3. Pemanggilan membentuk loan temporer yang terikat ke parameter reference, memvalidasi kind dan referent, melewatkan pointer native, lalu mengakhiri loan setelah call hanya bila callee tidak dapat menyimpan/return reference. Child loan tidak boleh melampaui parent.
4. Reference return hanya diperbolehkan bila signature menyatakan input region yang menjadi origin. Return local, owner moved, atau region yang tidak outlive result ditolak.
5. LLVM ABI menggunakan pointer typed terhadap referent/layout field yang sama pada caller dan callee. Lifetime tetap compile-time; ABI pointer bukan validasi lifetime.

## 5. Function arguments, return, Struct storage

Tidak ada reference parameter type untuk shared atau exclusive borrow, sehingga dua bentuk ini belum dapat di-typecheck dari source. Tidak ada aturan solver yang mempertahankan loan melalui call dan menutupnya tepat setelah callee selesai. Karena itu executable Phase 2.1 tidak membuktikan lintas-fungsi aliasing. Function return reference belum dapat mempertahankan origin loan ke caller dan tidak diimplementasikan.

Field Struct dibatasi ke scalar dan nested Struct by-value pada subset saat ini. Reference field tidak dapat dinyatakan. Storage reference juga belum aman: assignment/copy/move dapat menduplikasi exclusive alias atau melewati lifetime owner. Reference field dan Struct yang mengandungnya harus tetap ditolak jika kelak representasinya muncul sebelum region checking aktif.

Subset yang aman saat ini adalah local borrow yang didukung Phase 2.1, termasuk GEP projection dan loan ending eksplisit. Tidak ada klaim dukungan reference lintas fungsi, return, atau Struct storage.

## 6. AST/HIR parity

AST dan HIR tetap menjalankan analisis Perify yang sudah diuji di Phase 2.1. Strict-HIR membangun CFG dari HIR langsung dan tidak bergantung pada AST semantic path. Karena Phase 3 tidak menambah perilaku reference, tidak ada parity test reference baru yang dapat dibuat tanpa menambah sintaks atau fixture HIR yang tidak merepresentasikan program sumber produksi.

## 7. Native ABI/codegen

ABI saat ini menurunkan tipe scalar dan Struct by-value. LLVM `ptr` untuk `teks`, slot local, atau alamat field tidak otomatis menjadi reference Unicorn. Caller/callee parameter pointer, reference return, alignment contract untuk pointee, mutability check, dan provenance belum didefinisikan. Layout Struct/ABI tidak diubah. Tidak ada runtime borrow checker, VM, interpreter, atau GC yang ditambahkan.

## 8. Regression dan executable evidence

Tidak ada test Phase 3 yang mengklaim reference function boundary, return, region, atau Struct storage. Tes Phase 2.1 yang ada tetap membangun dan menjalankan executable untuk local field aliasing; pada validasi turn ini `ast_struct_codegen` lulus 20/20 dan strict-HIR no-AST lulus 30/30. Ini adalah bukti regresi baseline, bukan bukti parameter/return reference.

## 9. Oracle dan mutation

`cargo test -p vie-compiler perify:: -- --nocapture` dijalankan ulang pada source ini: 50 tes lulus; oracle ownership/loan mencetak 340 kasus (`ACCEPT=60`, `REJECT=280`) tanpa mismatch. Cakupan ini tidak mencakup reference type, region, function call propagation, reference return, atau Struct reference field.

Tidak ada oracle atau mutation Phase 3 yang dijalankan karena belum ada solver/type rule baru untuk diuji. Hasil Phase 2.1 yang tercatat sebelumnya (PRM 14 KILLED dan RSM 9 KILLED) adalah baseline terdokumentasi, bukan hasil rerun pada turn ini dan bukan mutation coverage untuk lifetime/reference. Kategori Phase 3 KILLED/SURVIVED/INVALID/NOT_APPLICABLE: belum diukur.

## 10. Diagnostic

Tidak ada diagnostic Phase 3 baru. Source type syntax reference tidak dikenali parser sebagai tipe; ini penolakan parser, bukan diagnostic lifetime. Belum tersedia diagnostic terstruktur untuk wrong reference kind, referent mismatch, invalid region, dangling return, borrow escape, atau owner invalidation lintas call. Penambahan kode diagnostic ditunda sampai semantik yang memicu tiap kondisi disahkan dan memiliki regression pipeline test.

## 11. File yang berubah

- `docs/UNICORN-REFERENCE-TYPES-LIFETIME-PHASE3.md` — laporan audit, proposal sintaks, arsitektur target, validasi, dan batasan Phase 3.

Tidak ada source pengguna yang dihapus/ditimpa. Semua perubahan source yang sudah ada sebelum task tetap terlihat di working tree.

## 12. Validasi aktual

Perintah berikut dijalankan pada source terbaru. Semua lulus:

| Perintah | Hasil |
|---|---|
| `cargo fmt --all` | exit 0 |
| `cargo fmt --all -- --check` | exit 0 |
| `cargo test -p vie-compiler perify:: -- --nocapture` | 50 passed; oracle 340 (60 ACCEPT, 280 REJECT), 0 mismatch |
| `cargo test -p vie-compiler --test ast_struct_codegen -- --nocapture` | 20 passed; termasuk build/run executable Phase 2.1 |
| `cargo test -p vie-compiler --no-default-features --features strict-hir --test hir_production_no_ast -- --nocapture` | 30 passed; termasuk executable strict-HIR Phase 2.1 |
| `cargo test --workspace` | exit 0 |
| `cargo test --workspace --no-default-features --features strict-hir` | exit 0 |
| `cargo clippy --workspace --all-targets -- -D warnings` | exit 0 |

Validasi ini membuktikan regresi baseline tetap lulus; tidak membuktikan kriteria Phase 3 yang belum diimplementasikan.

## 13. Fitur belum didukung, risiko, dan status

Belum didukung: first-class reference type produksi, reference parameter, loan lintas function boundary, dereference operation, reference return, full lifetime/region constraints, reference storage dalam Struct, passing dua sibling reference lintas fungsi, serta oracle/mutation untuk rules tersebut. Risiko utama bila fitur dilanjutkan tanpa rancangan adalah ABI pointer dapat membawa reference melewati origin loan, callee dapat mengembalikan/menyimpan pointer, dan caller dapat move owner sebelum alias selesai.

**Status akhir: PARTIAL.** Audit dan validasi Phase 2.1 selesai dan baseline terjaga. Definisi PASS Phase 3 belum terpenuhi. Langkah implementasi berikut yang sound adalah menetapkan RFC untuk grammar/type/dereference/lifetime relation, lalu mengimplementasikan satu model HIR reference dan region yang dipakai bersama oleh semantic checker, Perify CFG, HIR verifier, dan LLVM backend—bukan meloloskan pointer LLVM sebagai reference bahasa.
