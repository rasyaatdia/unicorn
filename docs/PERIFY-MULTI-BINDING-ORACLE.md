# Perluasan oracle multi-binding Perify

Status: **PARTIAL**. Perify AST tetap menjadi keputusan produksi. Perluasan ini menambah oracle bounded dan shadow cases; tidak membuktikan kesetaraan untuk semua program.

## Yang sebelumnya belum tercakup dengan baik

Oracle ownership sebelumnya hanya memodelkan satu parameter dan satu local. Oracle loan multi-ID memakai ruang ID kecil, tetapi tidak membedakan konflik antar owner dengan model semantik independen. Belum ada kelompok eksplisit untuk beberapa borrower dari owner berbeda, pemeriksaan isolasi konflik, cleanup beberapa loan sekaligus, dan state may/must pada setiap merge cleanup. Perluasan ini mengisi kombinasi tersebut tanpa mengulang baseline historis.

## Domain dan model referensi independen

| Model | Domain/batas | Bentuk graf | Jumlah |
|---|---|---|---:|
| Ownership state | 4 BindingId: satu parameter hidup dan tiga local; Declare/Move, panjang urutan ≤3 | Linear, diamond, loop | 1.200 CFG |
| Loan may/must | 3 loan: exclusive root owner A, shared child dari loan 0, shared root owner B; panjang urutan ≤3 | Linear, diamond, loop | 777 CFG |
| Cleanup eksplisit | Graf buatan tangan untuk nested ends, cabang, merge may/must, loop, parent-child, return, break, continue | Delapan graf dengan state masuk/keluar yang diassert | 8 CFG |
| Semantik dua owner | Borrow/read/write pada dua owner; exhaustif untuk urutan root-operation panjang ≤2 (1+8+64), ditambah 4 kasus targeted | Urutan bounded | 77 kasus |
| Source shadow tambahan | Dua atau lebih owner, borrower bersamaan, reborrow, move lintas owner, cabang, nested cleanup, return, continue | Fungsi yang dikompilasi melalui AST dan HIR | 11 program / 12 fungsi |

Ownership oracle menyimpan status untuk setiap binding dan menghitung fixed point dengan sweep sinkron atas graf, menggunakan enum state serta join referensi sendiri. Oracle may/must memakai himpunan integer terpisah dan menghitung gabungan `may` dengan union, `must` dengan intersection; state incoming dan outgoing tiap blok dibandingkan. Model dua-owner menerapkan transisi pada record owner masing-masing: loan menghalangi akses konflik pada owner yang sama, sementara aksi pada owner lain tetap independen. Expected result dihitung oleh model-model ini, bukan solver CFG produksi.

Kasus yang tidak terwakili oleh domain dan bentuk CFG di atas berstatus **UNKNOWN**. Batasnya meliputi kedalaman loan/CFG tak terbatas, lebih dari empat binding atau tiga loan pada enumerasi CFG, pola scope arbitrer, serta semua interaksi source-level yang mungkin.

## Cleanup dan identitas

Delapan CFG cleanup memeriksa state setelah event cleanup dan sesudah merge. Cakupannya meliputi beberapa loan berakhir bersama, cleanup berbeda antar cabang, satu jalur mempertahankan parent sehingga merge menghasilkan may-active tetapi tidak definitely-active, cleanup sebelum backedge, parent dan child pada terminasi berbeda, dan edge return/break/continue. Source shadow menambahkan scope bertingkat dan banyak owner. BindingId dan LoanId dipertahankan sebagai identitas terpisah; kasus source membandingkan hasil AST/HIR dan penolakan ketika lowering menghasilkan identitas tidak valid.

Pemetaan event yang diperiksa: Declare/Move per binding; Create/End per loan; owner loan; borrower loan; relasi parent-child; cleanup lexical; edge cabang/loop/return/break/continue; merge state may/must. CFG sintetis tidak membuktikan bahwa seluruh kemungkinan lowering source membentuk event yang benar, sehingga pemeriksaan shadow tetap diperlukan.

## Differential dan mutation

Suite pipeline menambahkan 11 program / 12 analisis fungsi dan memanggil pembanding AST/HIR. Model semantik dua-owner menjalankan 77 kasus bounded dan juga membandingkan hasil `perify_shadow`. Pada eksekusi final, mismatch, false acceptance, dan false rejection = 0; quality gates lulus sebagaimana dicatat dalam `PERIFY-MULTI-BINDING-CHECKPOINT.md`.

Mutasi tambahan ada pada `tests/differential/hir_multi_binding_mutation_suite.py`, dengan hasil terpisah di `tests/differential/HIR_MULTI_BINDING_MUTATION_RESULTS.toml`. Mutant menguji kolisi BindingId/LoanId, parent-child yang salah, cleanup satu loan yang mengakhiri semuanya, cleanup terlalu dini, merge may/must, cleanup break/continue, dan owner yang tertukar. Hanya mutant valid yang masuk denominator; INVALID dan EQUIVALENT dilaporkan terpisah. Hasil historis di `HIR_MUTATION_RESULTS.toml` tidak ditimpa.

## Rekomendasi

**Belum layak untuk migrasi produksi terpisah.** Perluasan meningkatkan bukti untuk kasus multi-binding dan cleanup, tetapi oracle tetap bounded; perbandingan AST/HIR juga memakai solver CFG produksi yang sama. Pertahankan Perify AST sebagai pemeriksa produksi. Migrasi memerlukan review independen tambahan, pembuktian bahwa mismatch tidak tersembunyi, dan cakupan CFG/source yang lebih luas.
