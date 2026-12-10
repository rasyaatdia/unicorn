# Nested place projection audit

Date: 2026-12-11.

| Layer | Status | Evidence |
|---|---|---|
| Internal place model | PARTIAL | Field, tuple, constant/dynamic index, dereference; paths up to depth 3 checked exhaustively. |
| Source grammar / AST | NOT SUPPORTED | Audited expression grammar has no field/index/tuple projection syntax. |
| HIR Perify source lowering | NOT SUPPORTED | Borrow/move source lowering is direct-binding based. |
| Production Perify | NOT SUPPORTED in audited subset | Internal representation is not evidence of source support. |

Enumeration covers 585 paths / 342,225 ordered pairs. Field/Tuple uncertainty mismatch was fixed; PCM-006 detects reverting it. No syntax is proposed or added. This remains a source coverage gap and cannot satisfy promotion gates.
