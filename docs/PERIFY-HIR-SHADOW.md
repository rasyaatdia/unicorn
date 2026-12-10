# Perify HIR dalam shadow mode

## Alur

Perify AST tetap menjadi oracle dan satu-satunya keputusan produksi. Setelah semantic analysis, compiler menurunkan AST menjadi HIR, menjalankan analisis AST dan HIR, lalu mengembalikan keputusan AST. API `perify_shadow` menyediakan pembandingan terukur untuk suite differential. Analisis HIR membangun CFG langsung dari `HirFunction`, `HirStmt`, dan `HirExpr`; tidak ada jalur HIR → AST.

```text
AST ──► Perify AST ──────────────┐
 │                               ├─► shadow comparison (diagnostic + CFG/state)
 └─► lowering ─► HIR ─► Perify HIR┘
                         │
                         └─► CFG solver netral bersama
```

Pembentuk CFG AST dan pembentuk CFG HIR terpisah. Kedua CFG memakai tipe CFG internal yang sama, verifier CFG, fixed-point ownership solver, loan-flow solver, dan diagnostik konflik. Builder HIR mengonsumsi node HIR langsung; solver umum dipakai bersama.

## Matriks pemetaan AST → HIR

| Informasi/event AST Perify | Representasi HIR | Pembentukan event / invariant | Pemeriksaan pembanding |
|---|---|---|---|
| Binding dan shadowing | `HirBinding.id: BindingId`, nama, span | Builder menjaga peta `BindingId HIR → binding CFG` dan lingkup bertingkat | Identitas dinormalisasi dengan nama + lokasi deklarasi |
| Parameter | `HirFunction.params` | Binding hidup pada entry, tanpa event deklarasi | State awal dan event read |
| Deklarasi nilai | `HirStmtKind::Let` | Evaluasi initializer, lalu `Declare` | Event dan ownership state per blok |
| Peminjaman bersama | `Let` berisi `Borrow { mutable: false }` | Buat shared loan pada borrower | Jenis loan, owner/borrower, span asal, state aktif |
| Peminjaman eksklusif | `Borrow { mutable: true }` | Buat exclusive loan | Konflik akses owner dan konflik loan |
| Identitas loan | `HirBinding.loan_id: Option<HirLoanId>` | Ditentukan saat lowering; diverifikasi unik/berurutan per fungsi dan hanya pada borrower | Loan dinormalisasi melalui borrower + source location |
| Peminjaman ulang | `Borrow` atas `Local(BindingId)` borrower | `ReborrowPlace`; parent loan dicari dari binding borrower | Relasi parent-child, suspensi, pemulihan |
| Baca nilai | `Local(BindingId)` | `ReadPlace` | Use-after-move dan konflik akses |
| Pemindahan kepemilikan | `Move(Local)` | `MovePlace` | State moved/maybe-moved beserta span |
| Assignment | `Assign { target: BindingId }` | RHS dahulu, lalu `WritePlace` | Status move dan konflik tulis |
| Pengakhiran eksplisit | `EndBorrow { binding }` | Menemukan `LoanId` borrower yang sama, emit `EndLoan(explicit)` | Loan aktif/berakhir dan diagnostik setelah vakh |
| Pembersihan lingkup | Struktur `HirBlock` | Emit end loan implisit saat keluar blok normal, return, break, continue | Event cleanup pada successor CFG |
| Percabangan | `If` dengan dua `HirBlock` | Branch, dua jalur, merge | Join state ownership dan loan |
| Loop | `Loop` | Header fixed-point, body, exit | Back-edge dan join loop |
| Return | `Return` | Cleanup loan lingkup lalu edge ke exit | Return edge dan state exit |
| Break / continue | `Break`, `Continue` | Cleanup ke kedalaman loop lalu edge ke exit/header | Edge kontrol dan cleanup |
| Panggilan/intrinsic/output | `Call`, `LibraryCall`, `Print`, `PrintErr` | Analisis argumen berurutan | Read event dan keputusan acceptance |
| CFG/aliran data | Dibangun terpisah dari AST/HIR | Verifier adjacency, reachability, ownership fixed point, loan may/must fixed point | Snapshot semua edge, event, state masuk/keluar per blok |
| Diagnostic | Span node HIR | Kode, baris, kolom dibandingkan; pesan bukan kontrak | Kode berbeda = perbedaan analyzer; lokasi berbeda dengan kode sama = normalisasi |

## Batasan dan cakupan

HIR semula tidak membawa `LoanId`. Field eksplisit `HirBinding.loan_id` kini diisi saat lowering deklarasi borrower. Verifier HIR memastikan ID tidak hilang, tidak dipasang pada binding biasa, dan berurutan secara deterministik per fungsi. Builder HIR memakai ID tersebut langsung, bukan menebak dari urutan node. ID binding solver dipetakan satu-ke-satu dari `BindingId` HIR saat deklarasi karena CFG internal memakai ruang ID lokal; trace membandingkan nama dan span terhadap ID AST yang dibuat terpisah.

Shadow suite awal 22 program/24 fungsi diverifikasi tetap utuh. Sepuluh program sumber tambahan memperluas suite menjadi 32 program/35 fungsi. Cakupan mencakup: shared/exclusive borrow, shared/exclusive reborrow, konflik owner/loan, move dan use-after-move, vakh/use-after-vakh, branch, loop bersarang, break/continue, return, pemanggilan fungsi, dan cleanup lingkup. Perbandingan mencakup acceptance, diagnostic ternormalisasi, event CFG, edge, state ownership masuk/keluar, serta state loan may/must. Ini cakupan regresi, bukan bukti untuk semua program. Kasus tambahan memasukkan nested branch, cabang dengan return, continue pada beberapa jalur, break loop bersarang, reborrow lintas lingkup, beberapa loan satu owner, move pada satu cabang, terminasi loan berbeda antarjalur, dan cleanup gabungan.

Perify HIR belum menggantikan AST pada jalur produksi. Grammar, API, LLVM backend, dan algoritma solver Perify AST tidak diubah.

## Oracle dan mutation checks

Oracle fixed-point memakai full-graph synchronous sweeps dan tipe state referensi sendiri, bukan transfer/worklist solver produksi. Hasil terakhir membandingkan 120 CFG ownership (linear, diamond, loop) untuk state masuk/keluar; 255 CFG loan multi-ID untuk may/must masuk/keluar; serta 777 CFG bounded untuk loan tunggal. Uji oracle semantik loan terpisah mencakup 182 urutan operasi linear dan 10 skenario reborrow/suspension. Cakupan oracle bounded ini tidak membuktikan seluruh state space CFG tak terbatas atau seluruh perilaku source.

Mutation suite HIR terpisah menjalankan 15 mutasi sumber di workspace sementara. Hasil: 15 KILLED, 0 SURVIVED, 0 INVALID, 0 EQUIVALENT; denominator score adalah KILLED + SURVIVED = 15. Ini skor hanya untuk inventory yang tercatat, bukan total mutasi yang pernah dipikirkan. Rincian eksekusi ada di `tests/differential/HIR_MUTATION_RESULTS.toml` dan runner di `tests/differential/hir_mutation_suite.py`.

## Tambahan multi-binding dan cleanup

Tambahan shadow mencakup 11 program/12 fungsi dengan shared dan exclusive loan pada owner berbeda, borrower serentak, reborrow, konflik yang terisolasi ke satu owner, move saat loan owner lain aktif, merge cabang, nested cleanup, return, continue, dan relasi parent-child. Oracle bounded menguji ownership 4 binding (1.200 graf), loan 3 ID (777 graf), serta delapan graf cleanup eksplisit. Model semantik dua-owner mengenumerasi 77 urutan/kasus. Definisi domain dan keterbatasan ada di [PERIFY-MULTI-BINDING-ORACLE.md](PERIFY-MULTI-BINDING-ORACLE.md).

Hasil tersebut tidak memperluas klaim ke seluruh program: solver AST/HIR tetap solver produksi yang sama, sedangkan oracle independen hanya memberi expected result dalam domain terbatas. Status produksi tetap menggunakan AST.

## Place conflict and reborrow shadow expansion (2026-12-11)

`hir_shadow_place_conflict_and_reborrow_source_matrix` adds six grammar-supported programs / six function analyses. It covers distinct-owner exclusive loans, same-owner shared siblings, shared/exclusive conflict, access through a suspended parent, moving an unrelated owner while a loan is active, and child termination followed by parent recovery. The test asserts expected acceptance, AST/HIR agreement, diagnostics and normalized CFG trace agreement (events/edges/ownership/loan states). Its bounded result is mismatch / false acceptance / false rejection **0 / 0 / 0**.

Nested fields, tuple projections, array indices and dereferences are not source-level cases: current grammar/lowering does not provide these place projections for Perify. Projection overlap is checked synthetically in the independent model and against the production overlap helper. See `PERIFY-PLACE-CONFLICT-ORACLE.md` for the boundary.

## Registry access discrepancy resolution (2026-12-11)

The independent contract and source-level AST tests allow a read through an active child while its exclusive ancestor is suspended. `LoanRegistry::check_access` previously rejected it by checking that ancestor as an unrelated conflicting loan. The helper now excludes the selected borrower's ancestor chain from that conflict scan, while still rejecting access through the suspended parent itself. AST production decisions, grammar and HIR shadow decisions were not changed. The direct regression and source cleanup test are listed in `PERIFY-REBORROW-DISCREPANCY.md`; the broader limits on shared CFG diagnostics remain.

## Mega-milestone shadow update (2026-12-11)

The milestone added `function_fallthrough_implicitly_ends_top_level_borrow` plus `hir_shadow_supported_statement_expression_feature_matrix` (4 programs / 6 function analyses). AST/HIR comparisons include acceptance, diagnostic code/location, CFG events/edges, ownership states and loan may/must. The full pipeline suite is 26/26 passing and the recorded bounded matrices have 0 mismatch / 0 false acceptance / 0 false rejection. This remains a finite corpus and shares CFG verifier, solver and diagnostics; nested projection remains internal-only. AST still decides production.

## Mega milestone rerun — 2026-12-11

Pipeline test count is now 27 (the previous workspace total was 106; current workspace is 107). The new source regression rejects borrowing after moving an owner and observes zero false acceptance/rejection or AST/HIR mismatch for that case. The 997-row differential manifest validator reports 12 prior diagnostic transitions as `PASS_TARGET_RESOLVED`; baseline P2.5 fields remain unchanged. The suite is still bounded and shares solver implementation, so this result is not proof of solver independence or full language equivalence.
