<div align="center">

# 🦄 VieUnicorn

**Bahasa pemrograman dengan sintaks Bahasa Indonesia.**

Compiler self-hosted · Native ARM64 · Termux Android

</div>

---

## Mulai dalam 3 langkah

```bash
pkg update -y
pkg install -y git coreutils

git clone https://github.com/vianarasyaaa/VieUnicorn.git
cd VieUnicorn
bash install-termux.sh
```

Buat program pertama:

```bash
cat > halo.un <<'UN'
#masukan <standar.layar>
program "Halo Dunia":
    :standar:layar: cetak("Halo dari VieUnicorn!");
:selesai
:akhir
UN

visya jalankan halo.un
```

Selesai. Perintah `visya` sekarang tersedia di Termux.

## Perintah inti

| Perintah | Fungsi |
|---|---|
| `visya bantuan` | Menampilkan bantuan |
| `visya jalankan file.un` | Kompilasi dan jalankan satu file |
| `visya cek` | Periksa konfigurasi `unicorn.vie` pada proyek |
| `visya bangun` | Bangun proyek yang memiliki `unicorn.vie` |
| `visya uji` | Jalankan pengujian proyek |

## Yang diperlukan

- Termux pada perangkat **ARM64 / aarch64**.
- Paket `git` dan `coreutils` untuk mengambil serta memasang proyek.
- Tidak memerlukan Rust, Cargo, Python, atau Gradle untuk alur penggunaan utama.

## Struktur proyek

- `bibit/` — compiler inti, source self-hosted, dan pustaka standar.
- `alat/` — source alat pengelola proyek dan pemasang `visya`.
- `contoh/` — contoh program untuk dipelajari.
- `tests/kasus/` — masukan uji regresi compiler.
- `bibit/emas/` — keluaran acuan untuk pengujian.
- `tests/` — skrip pengujian dan fixture.
- `docs/` — panduan singkat penggunaan.

## Panduan

- [Panduan Termux](docs/TERMUX.md)
- [Sintaks dasar](docs/BAHASA.md)
- [Struktur source](docs/STRUKTUR.md)
- [Terbitkan repository ke GitHub](docs/PUBLISH_GITHUB.md)

## Status

VieUnicorn masih berstatus **eksperimental**. Compiler yang disediakan menargetkan ARM64. Fitur bahasa dan pustaka dapat berubah pada rilis berikutnya.

## Hak cipta

**All Rights Reserved.** Source code VieUnicorn dilindungi hak cipta. Dilarang mengubah, membuat turunan, menyalin untuk distribusi, menjual, atau menerbitkan ulang source tanpa izin tertulis pemegang hak cipta. Lihat [LICENSE](LICENSE).

> Catatan: lisensi membatasi hak penggunaan secara hukum, bukan mengunci file secara teknis. Untuk membatasi siapa yang dapat melihat atau mengunduh source, simpan repository GitHub sebagai **Private**.
