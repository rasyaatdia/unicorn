# Perify cleanup ownership coverage

Date: 2026-12-11. **PARTIAL**: bounded CFG evidence, not proof for all source CFGs.

Eight joint ownership+loan fixtures supplement eight historical loan-only fixtures. They cover nested scope, child/parent cleanup, nested return, break/continue, different branch cleanup, branch move and ownership merge, loop-local loan, and intentionally invalid parent-before-child exit. Every node compares ownership (`Alive`, `Moved`, `MaybeMoved`) and loan may/must; suspension is independently projected from parent-child records. Loan may is union across paths; loan must is intersection.

The invalid fixture ends with active loan sets `{}` and `{1}` and must reject with `VUE-CFG-026`; valid exits have no active loan. Cleanup does not restore moved ownership. Review also found ordinary root-scope fallthrough emitted no `EndLoan` in either AST or HIR CFG. Both builders now emit it; an exit invariant rejects any reachable may-active loan at `ExitBlock`. Unit/source tests verify cleanup and deliberately removed cleanup.

Bound: `3*|V|` edges. Latest eight-graph run: 81 explored prefixes, 22 completed paths, 2 depth-pruned, 0 unreachable nodes, maximum depth 21; 233,280 candidate node-state combinations, 233,229 unobserved. Pruned loop histories are not proof of unreachable behavior. Current solver represents may/must loans and derives suspension via parent metadata; escaping/reference-return features are outside the audited language subset. **PARTIAL**.

---

## Mega milestone update — 2026-12-11

# Perify cleanup dan ownership — checkpoint mega milestone

Status: **PARTIAL**.

Kontrak menginventarisasi 16 kategori cleanup/place dan suite memiliki 8 CFG cleanup berbounded yang memeriksa ownership dan loan state di node/jalur keluar. Ownership mencakup Alive/Moved/MaybeMoved pada model referensi; loan memeriksa may/must serta relasi reborrow pada subset lokal. CFG mencakup nested cleanup, return, break/continue, branch/loop, borrower-parent cleanup dan beberapa jalur keluar.

Enumerator gabungan menambahkan 340 urutan bounded (panjang tiga, dua owner, dua jenis loan dan operasi read/write/move; konfigurasi tanpa borrow atau move dipangkas, ditambah empat fixture parent-child). Setiap hasil disimpan individual di `tests/differential/PERIFY-MEGA-ORACLE-CASES-2026-12-11.toml`: 60 ACCEPT, 280 REJECT. Delapan fixture cleanup sebelumnya tetap terpisah; 340 urutan bukan 340 CFG cleanup.

Perbaikan correctness: mencoba membuat loan atas owner yang sudah dipindahkan sebelumnya luput dari transfer solver. Pemeriksaan loan-create kini memeriksa ownership state. Regresi source `borrowing_an_owner_after_move_is_rejected_in_ast_and_hir` menegaskan diagnostic use-after-move; AST/HIR decision parity lulus pada corpus.

Batas: enumerasi memeriksa root place, tidak membuktikan semua urutan tak terbatas/semua loop. Nested projection masih internal. Status 16 kategori mencerminkan pemetaan tes bounded, bukan klaim seluruh cleanup bahasa terbukti.
