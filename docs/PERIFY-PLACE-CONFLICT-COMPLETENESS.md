# Perify place conflict coverage

Date: 2026-12-11. **PARTIAL**; source Struct field read/write paths reach the AST and HIR Perify CFG, while field-level loans and partial moves remain unsupported.

The independent `RefProjection` path model enumerates 585 paths (length 0..3, nine projection tokens) and 342,225 ordered pairs against `Place::overlap`. Tests include identical, parent/child, sibling fields, known tuple/constant-index disjointness, unknown overlap, owner filtering, shared/shared, shared/exclusive, exclusive/exclusive, read/read, read/write, write/write and move/access.

Layout facts for disjoint Struct fields are now scoped by `(root binding, full parent projection path, field pair)`. The previous `(root binding, field pair)` key could accidentally reuse a proof from one nested Struct at another nesting level where the same numeric field indexes referred to a different layout. Production `LayoutFacts` and the independent `RefLayout` oracle now retain the parent path, with regressions proving that proofs do not leak between sibling nested Structs or from root layout to nested layout. This is internal-model hardening only: production AST/HIR CFG now preserves nested field paths on read/write events, but the production solver still has no field-level loan creation or field-sensitive ownership states. It therefore does not enable field borrowing, disjoint field loans, or partial field moves.

Audit found the oracle classified divergent Field/Tuple paths as `Contains`, while production classifies them `Unknown`; oracle now reports `Uncertain`. The exhaustive comparison passes. Source Struct field reads/writes are supported and now preserve paths in AST/HIR Perify CFGs; loan creation and move operations remain direct-binding only. Indexing, tuple projection and dereference are not source claims. Field disjointness needs proof and otherwise remains conservative. No grammar change was made. Synthetic internal tests do not establish field-level loan support.

---

## Mega milestone update — 2026-12-11

# Perify place conflict — checkpoint mega milestone

Status: **PARTIAL; bounded internal model PASS**.

Model internal menguji place identik/berbeda, projection bersarang, overlap konservatif, shared/shared, shared/exclusive, exclusive/exclusive, read/write/move dan parent-child loan. Inventori sebelumnya mencatat 342.225 pasangan path projection internal; enumerasi tersebut bukan bukti dukungan field-level loan. Grammar mendukung akses/penugasan field Struct dan CFG kini mempertahankan jalurnya, tetapi operasi loan dan move tetap berbasis binding langsung.

Source-level coverage mencakup root binding, beberapa owner/loan, isolation antar-owner, konflik pada owner yang sama, serta retensi jalur baca/tulis field Struct pada CFG AST dan HIR. Move terhadap owner lain tidak boleh konflik hanya karena ada loan aktif pada owner berbeda. Borrow field, partial field move, dan indexing tetap **belum tersedia**.

Bukti utama: `loan_oracle.rs`, 340 hasil bounded `PERIFY-MEGA-ORACLE-CASES-2026-12-11.toml`, pipeline regressions dan `PERIFY-NESTED-PROJECTION.md`.
