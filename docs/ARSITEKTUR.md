# Arsitektur VieUnicorn 26

Pencipta dan pengembang: **Rasya**.

## Jalur kompilasi bootstrap

```text
sumber .un
   │
   ├── loader (#masukan dan berkas sumber)
   ▼
lexer (token + lokasi sumber)
   ▼
parser (Gaya A)
   ▼
AST terstruktur
   ▼
semantic analyzer dasar
   ▼
VieUnicorn IR (format .uobj, JSON berversi)
   ▼
VM runtime
   ├── binary Linux x86-64
   ├── binary Linux ARM64
   └── binary Android ARM64
```

IR tidak menyimpan instruksi khusus CPU. Inilah sebabnya satu `.uobj` dapat dipakai ulang oleh runtime yang dibangun untuk x86-64 maupun ARM64.

## Komponen source

| Lokasi | Tanggung jawab |
|---|---|
| `cmd/unicorn26/` | CLI compiler dan runtime |
| `internal/frontend/` | Lexer, token, AST, parser, dan analisis semantik |
| `internal/loader/` | Resolusi berkas sumber dan pustaka |
| `internal/ir/` | Format artifact portabel `.uobj` |
| `internal/runtime/` | Evaluasi AST/IR, lingkungan variabel, fungsi, kontrol alur, dan built-in |
| `internal/stdlib/` | Registry pustaka dan metadata katalog |
| `internal/native/` | Penulis ELF64 Linux x86-64/ARM64 untuk subset cetak teks literal |
| `internal/targets/` | Registry kombinasi OS/arsitektur compiler bootstrap |
| `bibit/lexer.un` | Lexer tahap-1 yang ditulis dalam VieUnicorn dan mengembalikan pasangan jenis/nilai token |
| `bibit/parser.un` | Parser struktur + Pratt parsial dalam VieUnicorn; membangun AST pernyataan, AST ekspresi, tautan akar ekspresi, dan metadata jumlah parameter fungsi |
| `bibit/semantic.un` | Semantic Analyzer tahap-2 untuk fungsi/prototipe, resolusi nama global/lokal, parameter, scope blok dasar, konstanta, tipe dasar, dan alur kontrol |
| `bibit/lexer.un`, `bibit/parser.un`, `bibit/semantic.un`, dan `bibit/sumber.un` | Seed tahap-4 yang menjalankan lexer, parser struktur/ekspresi, dan Semantic Analyzer tahap-2 melalui VM bootstrap |
| `pustaka/` | Modul baru, metadata API, dan status pemindahan |
| `docs/` | Kontrak sintaks serta dokumentasi arsitektur |
| `contoh/` | Contoh pemakaian pengguna |
| `tools/` | Utilitas shell, AWK, dan simulasi terminal; tidak seluruh skrip otomasi historis disertakan |
| `dist/` | Binary bootstrap Android ARM64 B27, runner C11, contoh ELF native, dan arsip binary lama B25/B4 di `dist/legacy/` |

## Arsitektur target

- `android/arm64`: binary compiler bootstrap B27 yang tersedia di root `dist/`; validasi langsung pada perangkat tetap diperlukan.
- `linux/amd64` dan `linux/arm64`: binary compiler lama B25 hanya tersedia sebagai arsip di `dist/legacy/bootstrap-25/`, bukan binary aktif yang selaras dengan source.
- Binary B4 untuk target tambahan disimpan di `dist/legacy/bootstrap-4/`. Tidak ada klaim bahwa binary historis itu cocok dengan source B27.
- Target toolchain lain dapat dibangun dari source atau melalui cross-build; matriks dan batasannya dijelaskan di `docs/PLATFORM.md`.

Backend native tahap awal tersedia untuk ELF Linux x86-64 dan ARM64, terbatas pada `cetak` teks literal tanpa impor. Backend ini menghasilkan ELF mandiri yang memanggil syscall `write` dan `exit`; ia tidak mengompilasi ekspresi, variabel, fungsi, kontrol alur, atau pustaka. PE/COFF Windows, Mach-O macOS, Android PIE native, ABI penuh, dan linker penuh belum tersedia.

## Keamanan runtime

- Akses indeks larik diperiksa saat runtime.
- Pembagian dengan nol menghasilkan galat.
- Ukuran larik dan jumlah iterasi memiliki batas pengaman.
- `gagal` hanya menjadi alur kegagalan eksplisit untuk blok `coba`.
- Modul yang belum dipindahkan ditolak saat `#masukan`.
- API memori mentah dan syscall belum diekspos sebagai built-in palsu.


## Backend native ELF tahap awal

`internal/native/` adalah backend pertama yang membuat ELF64 mandiri untuk Linux x86-64 dan Linux ARM64. Backend ini tidak memakai linker eksternal maupun libc. Ia menulis header ELF64 dan satu PT_LOAD RX, lalu mengeluarkan syscall Linux `write` dan `exit`.

Subset yang diterima saat ini hanya satu atau lebih pernyataan `cetak` dengan teks literal, tanpa `#masukan`. Fitur bahasa lain akan ditolak dengan diagnostik; compiler tidak boleh diam-diam beralih ke VM saat pengguna meminta `build-native`.

Perintah: `unicorn26 build-native sumber.un --target linux-x86_64 -o program`. Untuk AArch64, gunakan `--target linux-arm64`. ELF ARM64 pada rilis ini sudah dibuat dan header-nya diverifikasi, tetapi belum dieksekusi pada perangkat ARM64 fisik atau emulator. Backend ini belum membuat Android PIE, Windows PE, atau macOS Mach-O untuk program Unicorn.
