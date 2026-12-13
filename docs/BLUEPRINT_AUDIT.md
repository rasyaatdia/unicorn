# Audit Blueprint Unicorn 0.5-draft

**Tanggal:** 10 Desember 2026  
**Catatan status self-hosting 2026-12-13:** Audit ini merekam source pada 10 Desember, ketika compiler Unicorn dan bootstrap belum tersedia. Sejak itu bootstrap dasar Stage 1→2→3 telah terbukti dan IR Stage 2/3 identik. Workspace/CLI produksi `vie` tetap Rust, Stage 1 masih memakai Rust, dan self-hosting penuh belum selesai. Lihat [`UNICORN-SELF-HOSTING-STAGE2.md`](UNICORN-SELF-HOSTING-STAGE2.md).
**Sumber aktif:** paket `Agent-Tutorial/` yang dipasang dari `agent.zip`.  
**Integritas:** seluruh 28 berkas yang tercantum pada manifest cocok ukuran dan SHA-256; salinan ZIP asli `Agent-Tutorial/agent.zip` identik SHA-256 dengan ZIP di Unduhan; arsip historis blueprint awal tersedia di `Agent-Tutorial/riwayat/`.  
**Batas repository:** direktori kerja tidak memiliki metadata Git, sehingga branch, commit, dan status perubahan Git tidak dapat diverifikasi.

## Cakupan audit

Seluruh paket kanonis diperiksa: `AGENTS.md`, README, ADR dan daftar RFC, status awal, roadmap, inti compiler, sintaks, spesifikasi Perify, arsitektur ekosistem, empat dokumen pustaka, VTC, tiga matriks, referensi, contoh, catatan migrasi, release notes, manifest, dan arsip sumber. `perify.md` adalah spesifikasi besar; audit mencakup model nilai/loan/CFG, ownership, borrow/lifetime, memory/numeric/resource/concurrency/async safety, error recovery, capability/effect/taint, FFI, serialization, runtime hardening, IR/codegen, supply chain/bootstrap, threat model, diagnostics, tes, dan roadmap P0–P11.

## Keputusan yang menjadi kontrak

| Topik | Keputusan kanonis | Dampak implementasi |
|---|---|---|
| Identitas | Bahasa bernama **Unicorn**; VieUnicorn adalah nama historis/kompatibilitas sementara. | Dokumentasi produk memakai Unicorn; nama paket dan perintah `vie` masih lama dan kontrak CLI menunggu RFC. |
| Eksekusi | Native AOT; LLVM IR boleh sebagai backend IR, bukan VM/bytecode. | Build mengeluarkan executable native melalui LLVM/Clang. |
| Bootstrap | Rust sementara; jangan hapus sebelum bootstrap berulang, reproduksibilitas, dan jalur build normal tanpa Rust terbukti. | Pada snapshot audit 10 Desember 2026 workspace masih Rust-only dan bootstrap belum tercapai; status terbaru ada pada catatan 13 Desember di atas. |
| Sintaks | `{}` menutup blok; `hasil T` menyatakan tipe hasil; tidak memakai `->`; `buat` immutable, `ubah` mutable, `tetap` konstanta; `void` berarti tanpa nilai. | Jangan ubah parser melewati bagian yang telah diputuskan. |
| Entry | Konsep `utama() hasil void`; detail parameter dan exit status per platform masih terbuka. | Compiler MVP mensyaratkan bentuk tanpa argumen tersebut. |
| File | `.un`, `.vie`, `.vmd`, `.v` memiliki peran terpisah; format final `.v/.vmd` belum diputuskan. | `.vie` MVP ada; container dan package final belum ada. |
| Perify | Analisis statis-first yang meliputi memory/resource/concurrency/security, bukan sekadar move checker. | Implementasi harus diberi status peraturan dan batas klaim, bukan disebut selesai secara umum. |
| Platform/kernel | `ptfm.*` adalah adapter platform; `knl.*` tetap berjalan di user space kecuali target kernel terpisah. | Tidak ada asumsi akses privilege/kernel dari API pustaka. |

## Area yang masih menunggu RFC

RFC belum disahkan untuk keyword kondisi (`jika` vs `kalo`), terminator statement, API output/input, bentuk dan binding library-chain, grammar Corporate Hybrid, generic/trait, async/cancellation, FFI, format `.v/.vmd`, target support tiers, UI model, CLI contract, capability/effect syntax, dan Copy-vs-Move traits. Contoh ilustratif bukan kontrak. Perubahan grammar, ABI, package, keamanan, atau API publik tidak boleh diputuskan diam-diam.

## Inventaris arsitektur yang ditargetkan

Pipeline kanonis: Source Manager → lexer → parser/AST → resolver/module graph → semantic/type system → typed HIR → Perify di HIR/CFG/MIR → MIR/LIR → verifier dan optimizer → LLVM/native backend → object dan linker → executable. Source spans, verifier per tahap, diagnostic Indonesia berkode stabil, source mapping, deterministic build, dan audit toolchain melintasi pipeline.

Perify menargetkan identitas symbol/value/place/allocation/borrow/region/resource/task/capability, state lattice dan CFG fixed point; partial move/drop, borrow/reborrow/lifetime, pointer/bounds/alignment, resource cleanup, concurrency/async/cancellation, capability/effect/taint/secret, FFI, serta preservasi invariant pada optimizer dan supply chain. Tiap rule memerlukan tes positif/negatif, branch/loop/regression, diagnostic, dan fuzz/property bila relevan.

Ekosistem target mencakup standard library portabel, platform SDK berbasis capability/permission, API kernel-facing user-space, tiga keluarga UI (`ui.html`, `ui.sdk`, `ui.trml`), serta VTC (VUC, VBM, VPK, VLK, VDB, VFM, VTS, VDI, VCC, VCA). Target platform memerlukan OS, ISA, ABI, object format, triple/data layout, SDK/sysroot/linker/runtime, dan tes build-link-run di target; LLVM mengenali target bukan bukti dukungan.

Roadmap memiliki gerbang fase 0–11: baseline; bootstrap; semantic/native AOT; tipe/IR; Perify ownership/memory; resource/concurrency; pustaka standar; platform/kernel/UI; VTC/package; cross compilation; self-host bertahap; stabilisasi. Kelulusan satu `cargo build` tidak menandakan fase lengkap.

## Audit implementasi `Unicorn/`

| Subsistem | Hasil inspeksi saat ini |
|---|---|
| Workspace | Enam paket Cargo Rust; dependency internal; semua implementasi compiler/bootstrap dalam Rust. |
| Frontend | Lexer/parser/AST subset berjalan, spans tersedia; recovery multi-error dan Unicode penuh belum ada. |
| Modul | `masukan` lokal dibaca rekursif dan dibatasi root source; alias, visibility, package graph belum ada. |
| Semantik/tipe | Resolver, signature, scope dasar, tipe `void/i32/i64/bool/teks`, mutabilitas dan return subset. |
| Perify | CFG subset eksplisit, verifier, BindingId dan solver worklist fixed-point; state `Hidup/Dipindah/MungkinDipindah`. P2.1 menghubungkan event loan, resign, scope cleanup, konflik akses dan reborrow langsung ke CFG loan fixed-point (may/must state); Place source terbatas pada binding langsung, belum mendukung field/index/pointer. Region/lifetime dan analisis tipe/resource lain belum ada. |
| IR/optimizer | AST tervalidasi + signature; verifier dasar; integer constant folding. Bukan HIR/CFG/MIR/LIR penuh; pass tidak diverifikasi ulang. |
| Backend | LLVM IR dibangun Rust dan Clang melakukan codegen/link; native Android AArch64 host pernah build-run. Bukan klaim target Android universal. |
| Runtime/pustaka | Runtime crate Rust belum ditautkan otomatis; `mtk.tambah/kurang` serta output native hanya subset. |
| VTC | CLI bootstrap, manifest `.vie`, local source graph, build/run/check/format/doctor/clean subset; package manager, command VTS/VDB, lock/cache/provenance dan CLI contract tests belum ada; compile-fail/native integration harness berbasis tes Cargo tersedia. |
| Self-hosting | Pada snapshot audit 10 Desember 2026, compiler source Unicorn belum mengompilasi dirinya; sejak itu bootstrap dasar Stage 1→2→3 terbukti. |

Catatan bukti dan pekerjaan tersisa ada di `STATUS.md`. Materi sumber tidak diedit oleh implementasi.
