# Perify mutation inventory — checkpoint 2026-12-11

Status: **PASS untuk inventori 45 ID yang direrun pada source ini; PARTIAL untuk coverage mutation seluruh bahasa**.

Empat inventori direrun terpisah pada source terbaru, masing-masing dalam workspace sementara: 18 baseline `MUT`, 10 place `PRM`, 9 reborrow `RSM`, dan 8 cleanup `PCM`, total **45 ID unik**. Hasil gabungan terbaru: **45 KILLED, 0 SURVIVED, 0 INVALID, 0 EQUIVALENT, 0 HARNESS_ERROR**. Setiap file menyimpan identitas mutant, target, command, exit status, assertion failure, dan output tail.

Rerun terbaru menjalankan delapan mutant PCM-001..008 dalam workspace sementara: **8 KILLED, 0 SURVIVED, 0 INVALID, 0 EQUIVALENT, 0 HARNESS_ERROR**. PCM-008 menghilangkan diagnostic ownership saat loan dibuat atas owner moved dan terbunuh oleh test `borrowing_an_owner_after_move_is_rejected_in_ast_and_hir`. Hasil terbaru disimpan individual di empat file `*-FINAL-RERUN-2.toml`; arsip historis tidak ditimpa.

Validator P2.6 melaporkan rerun baseline tersendiri 18/18 KILLED, 0 survived/invalid. Inventori lainnya tetap memiliki provenance masing-masing. Mutant tersebut mewakili kelas risiko terpilih, bukan seluruh kemungkinan bug semantic bahasa; coverage bahasa tetap terbatas pada kontrak source saat ini.

Rerun lengkap paling akhir (sesudah perubahan native output/reproducibility) berada pada empat artefak `*-FINAL-RERUN-2.toml`; hasil `*-FINAL-CURRENT.toml` sebelumnya dipertahankan sebagai percobaan terpisah.
