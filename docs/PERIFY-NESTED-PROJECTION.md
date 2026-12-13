# Nested place projection audit

Date: 2026-12-11.

| Layer | Status | Evidence |
|---|---|---|
| Internal place model | PARTIAL | Field, tuple, constant/dynamic index, dereference; paths up to depth 3 checked exhaustively. |
| Source grammar / AST | PARTIAL | Struct field reads (`obj.field`) and nested field writes (`obj.a.b`) exist; array/index/tuple/dereference projections are not exposed. |
| HIR Perify source lowering | PARTIAL | HIR read/write nodes retain verified field indexes; borrow/move source lowering remains direct-binding based. |
| Production Perify CFG paths | PARTIAL | AST/HIR CFG now retain typed field-index paths for reads and writes rooted at bindings; AST/HIR path traces are compared. Borrow creation remains direct-binding only. |
| Field-level loan decisions | NOT SUPPORTED | Loan creation still targets a whole binding; layout facts are not yet used to permit disjoint field loans. |
| Partial field move / cleanup | NOT SUPPORTED | `vlih obj.field` remains rejected until projection-aware ownership states and aggregate cleanup are implemented. |

Enumeration covers 585 paths / 342,225 ordered pairs. Field/Tuple uncertainty mismatch was fixed; PCM-006 detects reverting it. No syntax is proposed or added. This remains a source coverage gap and cannot satisfy promotion gates.

---

## Mega milestone update — 2026-12-11

# Nested projection coverage

## Status

Internal place model: **PASS untuk enumerasi bounded yang dicatat**. Perify produksi: **PARTIAL** untuk jalur read/write field; field-level loan, partial move, dan array/index projection tetap menjadi coverage gap.

Internal oracle merepresentasikan root dan projection path terpisah dari tipe AST/solver dan menguji overlap/uncertainty hingga depth tiga; inventori sebelumnya berisi 585 path dan 342.225 pasangan. Aturan konservatif mempertahankan overlap uncertain ketika layout tidak membuktikan dua field disjoint. Array/index dan dereference mengikuti model internal yang konservatif.

Tidak ada sintaks source baru yang ditambahkan. `obj.field` sudah merupakan akses Struct pada grammar; checkpoint ini hanya mempertahankan jalurnya di CFG. Belum ada klaim bahwa `obj.field` dapat dipinjam atau dipindahkan secara terpisah, dan `obj[i]` belum menjadi fitur source.


## Production CFG projection-path checkpoint

The next foundation stage records `obj.field` reads and `obj.a.b` writes as `Place` projections in both AST and HIR CFG instructions. AST resolves field names through the verified Struct declaration layout; HIR already carries verified field indexes. The shared CFG verifier checks that the projected place root matches the event binding, and AST/HIR traces compare the complete path. This is information preservation only: it does not enable borrowing individual fields, prove field disjointness in the production loan solver, or permit partial field moves.

---

## Field ownership phase 1 — implementation prepared

The subsequent implementation adds projection-aware ownership state for verified Struct fields in both AST and HIR CFG builders. `vlih paket.titik.x` records a move at that exact projection; a different sibling field can remain readable, and assigning a replacement to the moved field clears that projection's moved state. A read/move of the root aggregate is rejected while any descendant field remains moved. Branch joins retain `MungkinDipindah` on the exact field path.

New diagnostic: `VUE-PERIFY-005` for access to a moved/partially moved projection. The implementation continues to treat unknown projection relations conservatively. Borrowing still targets the root binding; disjoint-field loans, field reborrow, and per-field cleanup/drop are not implemented. Strict-HIR remains subject to its own full test gate and does not imply promotion to the default compiler path.

Source and regressions: `crates/vie-compiler/src/perify.rs`, `crates/vie-compiler/src/perify/hir.rs`, `crates/vie-compiler/tests/ast_struct_codegen.rs`, and `crates/vie-compiler/tests/hir_production_no_ast.rs`. See `PERIFY-FIELD-OWNERSHIP-PHASE-1.md` for the exact contract and commands. Cargo verification is pending on Termux; this section records implementation intent, not a verified pass.
