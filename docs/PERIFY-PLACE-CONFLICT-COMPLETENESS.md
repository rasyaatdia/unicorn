# Perify place conflict coverage

Date: 2026-12-11. **PARTIAL**; nested projections are internal-only.

The independent `RefProjection` path model enumerates 585 paths (length 0..3, nine projection tokens) and 342,225 ordered pairs against `Place::overlap`. Tests include identical, parent/child, sibling fields, known tuple/constant-index disjointness, unknown overlap, owner filtering, shared/shared, shared/exclusive, exclusive/exclusive, read/read, read/write, write/write and move/access.

Audit found the oracle classified divergent Field/Tuple paths as `Contains`, while production classifies them `Unknown`; oracle now reports `Uncertain`. The exhaustive comparison passes. Source grammar/AST/HIR Perify audited here support direct bindings only; `obj.field`, indexing, tuple projection and dereference are not source claims. Field disjointness needs proof and otherwise remains conservative. No grammar change was made. Synthetic internal tests do not fill source-language coverage.

---

## Mega milestone update — 2026-12-11

# Perify place conflict — checkpoint mega milestone

Status: **PARTIAL; bounded internal model PASS**.

Model internal menguji place identik/berbeda, projection bersarang, overlap konservatif, shared/shared, shared/exclusive, exclusive/exclusive, read/write/move dan parent-child loan. Inventori sebelumnya mencatat 342.225 pasangan path projection internal; enumerasi tersebut bukan bukti dukungan syntax source. Grammar saat ini mengekspos binding langsung untuk operasi loan dan tidak menyediakan field/index projection pada Perify.

Source-level coverage mencakup root binding, beberapa owner/loan, isolation antar-owner dan konflik pada owner yang sama. Move terhadap owner lain tidak boleh konflik hanya karena ada loan aktif pada owner berbeda. Dukungan field/index di grammar maupun production AST/HIR dinyatakan **belum tersedia**.

Bukti utama: `loan_oracle.rs`, 340 hasil bounded `PERIFY-MEGA-ORACLE-CASES-2026-12-11.toml`, pipeline regressions dan `PERIFY-NESTED-PROJECTION.md`.
