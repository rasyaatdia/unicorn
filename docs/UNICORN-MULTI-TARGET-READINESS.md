# Multi-target readiness

Status: **PARTIAL untuk host Android AArch64; target lain belum diverifikasi**.

| Target | Bukti aktual |
|---|---|
| Android AArch64 | Host Termux saat ini `aarch64-linux-android`; native smoke berjalan dengan LLVM 21.1.8. Ini host execution, bukan cross-target build Android. |
| Linux x86-64/AArch64 | Belum diuji pada host Linux terpisah. |
| Windows x86-64 | Belum diuji; ABI/linker/runtime tidak diaudit. |
| macOS x86-64/AArch64 | Belum diuji; ABI/linker/runtime tidak diaudit. |
| ARMv7, x86, RISC-V32/64 | Belum diuji. LLVM backend availability saja tidak dihitung sebagai dukungan. |

Backend native mengambil target triple dari Clang host. Build crate saat ini menolak target non-host; target triple, data layout, ABI, linker, dan portabilitas runtime perlu didefinisikan sebelum cross-target disebut tersedia.
