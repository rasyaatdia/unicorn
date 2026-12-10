# Nested place projection audit

Date: 2026-12-11.

| Layer | Status | Evidence |
|---|---|---|
| Internal place model | PARTIAL | Field, tuple, constant/dynamic index, dereference; paths up to depth 3 checked exhaustively. |
| Source grammar / AST | NOT SUPPORTED | Audited expression grammar has no field/index/tuple projection syntax. |
| HIR Perify source lowering | NOT SUPPORTED | Borrow/move source lowering is direct-binding based. |
| Production Perify | NOT SUPPORTED in audited subset | Internal representation is not evidence of source support. |

Enumeration covers 585 paths / 342,225 ordered pairs. Field/Tuple uncertainty mismatch was fixed; PCM-006 detects reverting it. No syntax is proposed or added. This remains a source coverage gap and cannot satisfy promotion gates.

---

## Mega milestone update — 2026-12-11

# Nested projection coverage

## Status

Internal place model: **PASS untuk enumerasi bounded yang dicatat**. Source grammar dan Perify produksi: **NOT SUPPORTED / coverage gap** untuk field dan array/index projection.

Internal oracle merepresentasikan root dan projection path terpisah dari tipe AST/solver dan menguji overlap/uncertainty hingga depth tiga; inventori sebelumnya berisi 585 path dan 342.225 pasangan. Aturan konservatif mempertahankan overlap uncertain ketika layout tidak membuktikan dua field disjoint. Array/index dan dereference mengikuti model internal yang konservatif.

Tidak ada sintaks source baru yang ditambahkan dan tidak ada klaim bahwa `obj.field` atau `obj[i]` dapat dipinjam melalui grammar Unicorn. Perluasan grammar membutuhkan keputusan desain dan regression tersendiri.
