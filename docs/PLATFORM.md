# Dukungan Perangkat dan Platform VieUnicorn 26

**Pencipta dan pengembang: Rasya**  
**Baseline source: 26.0.0-bootstrap.27 (B27)**

## Arti dukungan pada generasi bootstrap

Pada generasi ini, target perangkat berarti binary **compiler bootstrap + VM** dapat dibangun untuk kombinasi sistem operasi dan CPU tersebut menggunakan Go toolchain. Program `.uobj` adalah IR portabel yang dijalankan oleh VM pada perangkat tujuan.

Backend native program Unicorn kini tersedia sebagai tahap awal hanya untuk ELF Linux x86-64 dan ARM64, dan terbatas pada pernyataan `cetak` teks literal tanpa impor. Fitur bahasa lain belum didukung backend tersebut; ELF x86-64 sudah dijalankan, sedangkan ELF ARM64 baru diverifikasi strukturnya. Ini **bukan** klaim bahwa compiler sudah menghasilkan executable native umum untuk semua perangkat. Binary bootstrap yang cross-compile juga perlu diuji pada perangkat/OS fisiknya sebelum dinyatakan sebagai rilis tervalidasi.

## Matriks target

| Keluarga | Sistem/arsitektur | Jenis perangkat |
|---|---|---|
| Android | ARM64 | Ponsel, tablet, TV ARM64; binary bootstrap dibangun pada paket ini |
| Android | ARM 32-bit, x86-64, x86 | Target toolchain tercatat, tetapi memerlukan Android NDK + external linker; binary belum disertakan |
| Linux | x86-64, x86, ARM64, ARM 32-bit | PC, laptop, SBC, perangkat embedded Linux, server |
| Linux | RISC-V 64, LoongArch 64, POWER 64 LE, IBM Z, MIPS 64 LE | Workstation/server/perangkat dengan CPU terkait |
| Windows | x86-64, ARM64, x86, ARM 32-bit | PC, laptop, tablet |
| macOS | Intel x86-64, Apple Silicon ARM64 | Mac |
| BSD | FreeBSD, OpenBSD, NetBSD pada x86-64 dan ARM64 | Workstation/server |
| Web | WASI WebAssembly, JavaScript WebAssembly | Runtime WASI atau host JavaScript yang kompatibel; dua binary bootstrap berhasil dibangun |

Inventaris aktual `dist/` pada snapshot ini lebih sempit daripada matriks toolchain di atas. `dist/unicorn26-android-arm64` adalah compiler bootstrap B27 yang selaras dengan source, tetapi masih perlu validasi langsung pada perangkat Android/Termux. `dist/vu-cfir-runner` adalah Native CFIR Runner C11 untuk Android ARM64. Dua executable ELF di `dist/native-examples/` hanya contoh native minimal.

Binary compiler Linux ARM64 dan x86-64 pada `dist/legacy/bootstrap-25/` berasal dari B25. Binary compiler pada `dist/legacy/bootstrap-4/` berasal dari B4. Keduanya dipertahankan sebagai arsip historis dan bukan binary rilis yang selaras dengan source B27. Binary compiler aktif untuk target lain tidak disertakan. Karena itu, tabel matriks menunjukkan target toolchain atau sasaran desain, bukan jaminan tersedianya artefak rilis maupun pengujian perangkat fisik.

Catatan rilis historis pernah menyebut otomasi cross-build, tetapi script otomatisasi matriks tersebut tidak disertakan dalam snapshot repositori ini. Status `cross-built` berarti binary berhasil dibuat pada proses build sebelumnya; status itu tidak membuktikan binary telah dijalankan pada perangkat sasaran. Target `requires-android-ndk` memerlukan NDK dan external linker. Lihat `../dist/README.md` untuk inventaris dan checksum setiap kelompok binary.

## Tidak termasuk dalam klaim generasi ini

- Bare-metal microcontroller tanpa OS/runtime Go.
- Firmware UEFI/BIOS, kernel mandiri, bootloader, dan hypervisor.
- Backend native penuh ke ELF/PE/Mach-O. Backend ELF Linux x86-64/ARM64 yang tersedia masih subset `cetak` teks literal.
- Akses GPU, kamera, sensor, modem, atau perangkat khusus secara otomatis. Fitur tersebut memerlukan backend OS dan driver/API yang sesuai.
- Seluruh versi OS dan seluruh ABI vendor. Versi minimum perlu divalidasi per target.
- iOS sebagai aplikasi App Store. Target Go iOS membutuhkan toolchain Apple, signing, dan integrasi aplikasi khusus.

## Cross-build

Contoh cross-build manual untuk Linux ARM64:

```sh
GOOS=linux GOARCH=arm64 CGO_ENABLED=0 \
  go build -trimpath -o dist/unicorn26-linux-arm64 ./cmd/unicorn26
```

Contoh cross-build untuk Windows x86-64:

```sh
GOOS=windows GOARCH=amd64 CGO_ENABLED=0 \
  go build -trimpath -o dist/unicorn26-windows-amd64.exe ./cmd/unicorn26
```

Untuk Android, siapkan Android NDK dan konfigurasi linker yang sesuai; jangan menggunakan target Linux sebagai pengganti Android. Hasil cross-build adalah executable compiler/VM bootstrap untuk host yang disebut pada nama file, bukan executable native umum dari setiap program `.un`. Pengecualian terbatas ada pada `build-native`, yang hanya membuat ELF Linux x86-64/ARM64 untuk `cetak` teks literal.

## IR portabel

`.uobj` tidak menyertakan instruksi CPU tertentu. Program yang sama dapat dibawa ke target berbeda selama:

1. Binary VM VieUnicorn tersedia untuk OS/CPU perangkat.
2. Fitur runtime dan pustaka yang dipakai ada pada target tersebut.
3. I/O, filesystem, dan API platform yang dipakai cocok dengan sistem tujuan.

Satu file IR tidak membuat semua API perangkat otomatis lintas platform. Modul OS-spesifik tetap harus dipisahkan dari pustaka standar.
