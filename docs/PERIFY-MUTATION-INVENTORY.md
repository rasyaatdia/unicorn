# Perify mutation inventory — checkpoint 2026-12-11

Status: **PARTIAL**.

Contract inventory berisi 45 ID unik: 44 hasil dari arsip/rerun historis P2.6, place/reborrow, reborrow semantics, dan cleanup; satu ID PCM-008 merupakan hasil tambahan dari rerun aktual. Kategori contract saat ini menghitung 45 KILLED, 0 SURVIVED, 0 INVALID, 0 EQUIVALENT, 0 HARNESS_ERROR. Angka agregat itu mencampur umur bukti dan bukan rerun ulang seluruh 45 mutant pada source terbaru.

Rerun cleanup round 2 menjalankan delapan mutant PCM-001..008 dalam workspace sementara: **8 KILLED, 0 SURVIVED, 0 INVALID, 0 EQUIVALENT, 0 HARNESS_ERROR**. PCM-008 menghilangkan diagnostic ownership saat loan dibuat atas owner moved dan terbunuh oleh test `borrowing_an_owner_after_move_is_rejected_in_ast_and_hir`. Hasil individual/command/status/trace disimpan di `tests/differential/PERIFY-COMPLETENESS-MUTATIONS-2026-12-11-ROUND2.toml`. Arsip `...-FINAL.toml`, P2.5 dan P2.6 tidak ditimpa.

Validator P2.6 melaporkan rerun baseline tersendiri 18/18 KILLED, 0 survived/invalid. Inventori lainnya tetap memiliki provenance masing-masing. Gate mutation tidak disebut selesai menyeluruh karena hanya delapan cleanup mutant yang direrun pada tree mutakhir; strategi rerun penuh masih perlu dijalankan pada final source.
