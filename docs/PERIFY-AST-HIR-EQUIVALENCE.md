# AST/HIR equivalence — checkpoint

Status: **PASS untuk corpus bounded; PARTIAL untuk kesetaraan bahasa penuh**.

Validator manifest menghitung 997 stable cases: 777 CFG ownership/loan, 182 linear, 10 reborrow, 19 pipeline borrowing, dan 9 pipeline cleanup. Pipeline suite mencakup 27 test termasuk cleanup, binding identity, loan conflict, reborrow, native behavior, dan move-then-borrow.

Pada korpus yang direkam: unexplained mismatch 0, false acceptance 0, false rejection 0. Dua belas varians kode diagnostic lama diselesaikan dengan prioritas diagnostic berdasarkan source location; `MANIFEST.toml` menyimpan nilai P2.5 historis dan nilai aktual baru secara terpisah, dengan tracking `TRACK-PERIFY-DIAG-001` di `PERIFY-DIAGNOSTIC-PRIORITY-RESOLUTION.md`.

Batas: AST dan HIR berbagi solver CFG/dataflow/diagnostic. Kesamaan ini bukan bukti independen kebenaran solver. Perbandingan traces berlaku pada kasus terdaftar, bukan seluruh input bahasa.
