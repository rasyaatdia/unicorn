# Perify mutation inventory

Date: 2026-12-11. Historical archives preserved.

The current final individual-result artifact is `tests/differential/PERIFY-COMPLETENESS-MUTATIONS-2026-12-11-FINAL.toml`, SHA-256 `92f0082700039d9978f522e293d243658d8dfade2911da71f453f4e50f8d1579`. It records ID, source, rule, command, test, exit, assertion/output and category.

| Inventory | KILLED | SURVIVED | INVALID | EQUIVALENT | HARNESS_ERROR |
|---|---:|---:|---:|---:|---:|
| Current cleanup/projection | 7 | 0 | 0 | 0 | 0 |
| Recorded P2.5/P2.6 rerun | 18 | 0 | 0 | 0 | 0 |
| Place/reborrow extension | 10 | 0 | 0 | 0 | 0 |
| Reborrow semantics | 9 | 0 | 0 | 0 | 0 |

Denominator 44 across these four recorded inventories, not a lifetime inventory. All seven new linked tests failed by assertion under mutation (exit 101). Historical attempts remain separate. Kills show targeted sensitivity only, not bug absence; source projection and broader solver mutation coverage remain incomplete.
