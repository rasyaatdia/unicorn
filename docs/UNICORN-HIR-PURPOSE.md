# UNICORN HIR PURPOSE STATEMENT

## Tujuan

HIR (High-level Intermediate Representation) merupakan representasi internal utama yang dituju compiler Unicorn. HIR menjadi fondasi pemrosesan semantik, Perify, optimisasi, dan code generation. Dalam arsitektur akhir, AST tidak lagi menentukan keputusan produksi setelah lowering ke HIR.

## Peran AST

AST merepresentasikan struktur sintaksis hasil parsing. Selama migrasi AST dipertahankan sebagai masukan frontend, pembanding lowering, dan referensi pengujian. AST tidak boleh menjadi jalur produksi permanen.

## Peran HIR

HIR ditujukan sebagai sumber utama identitas binding/node, tipe, scope, control flow, ownership/borrowing, reborrow, place conflict, cleanup, Perify, optimisasi, dan LLVM IR generation.

## Prinsip validasi

AST/HIR equivalence menguji kesetaraan hasil yang dapat dibandingkan; independent oracle menguji solver terhadap kontrak semantik; production regression menguji jalur HIR yang benar-benar dipakai. Ketiganya bukan bukti yang saling menggantikan. Shared solver hanya berlaku sampai P2.9 atau 90 hari dari pengesahan purpose statement, mana yang lebih dahulu.

## Kebijakan promosi

HIR hanya boleh mengambil keputusan produksi setelah keenam gate terukur dalam `VERIFICATION_CONTRACT.toml` terpenuhi dan diverifikasi. Bila satu gate belum terpenuhi, AST tetap menjadi keputusan produksi dan HIR tetap shadow/opt-in.

## Status aktual

Pada checkpoint 2026-12-11, produksi default masih memanggil semantic checker dan Perify AST. Feature `strict-hir` menyediakan jalur opt-in HIR dengan test native, tetapi modul AST reference masih dikompilasi dan strict route belum mencakup optimisasi HIR mandiri. HIR belum dipromosikan.
