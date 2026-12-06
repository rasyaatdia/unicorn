# Inventaris Binary VieUnicorn 26

Direktori ini memisahkan artefak yang selaras dengan source saat ini dari binary compiler historis yang berasal dari generasi berbeda. Pemisahan ini mencegah binary lama dianggap sebagai rilis B27.

## Artefak aktif dalam snapshot

| File | Target | Keterangan |
|---|---|---|
| `unicorn26-android-arm64` | Android ARM64 | Compiler bootstrap `26.0.0-bootstrap.27`; cross-build dan masih perlu validasi langsung pada Android/Termux |
| `vu-cfir-runner` | Android ARM64 | Native CFIR Runner C11; source berada di `../native/cfir/` dan `../native/hostabi/` |
| `native-examples/native-halo-linux-x86_64` | Linux x86-64 | Contoh ELF minimal yang dihasilkan backend native tahap awal |
| `native-examples/native-halo-linux-arm64` | Linux ARM64 | Contoh ELF minimal yang dihasilkan backend native tahap awal |

Binary compiler Android ARM64 selaras dengan versi pada source `cmd/unicorn26/main.go`. Meski demikian, keberadaan binary dalam arsip tidak membuktikan bahwa binary sudah diuji pada semua perangkat Android.

## Binary historis

Arsip awal memuat binary dari beberapa generasi compiler. Binary tersebut tetap disimpan, tetapi dipindahkan ke `legacy/` agar tidak disalahartikan sebagai rilis aktif:

- `legacy/bootstrap-25/`: compiler Linux ARM64 dan Linux x86-64 versi `26.0.0-bootstrap.25`.
- `legacy/bootstrap-4/`: binary versi `26.0.0-bootstrap.4` untuk target yang tercantum pada nama file.

Jangan memakai binary historis sebagai pengganti compiler dari source B27. Untuk host yang belum memiliki binary aktif, bangun compiler dari source menggunakan Go toolchain yang sesuai.

## Verifikasi checksum

Dari direktori ini, verifikasi artefak aktif dan contoh native:

```sh
sha256sum -c SHA256SUMS
```

Untuk kelompok historis, jalankan secara terpisah:

```sh
(cd legacy/bootstrap-25 && sha256sum -c SHA256SUMS)
(cd legacy/bootstrap-4 && sha256sum -c SHA256SUMS)
```

Checksum yang cocok hanya memverifikasi integritas byte terhadap manifest. Checksum bukan audit keamanan supply-chain dan bukan bukti keberhasilan eksekusi pada setiap target perangkat.
