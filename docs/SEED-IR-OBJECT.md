# Object Runtime Seed — Bootstrap 25

## Tujuan

`bibit/ir_object.un` menambahkan dukungan objek pada VM seed yang sebelumnya hanya menyimpan KOSONG/ANGKA/TEKS/BOOLEAN. Modul ini dihubungkan ke tagged value B21 dan VM/Function Runtime B20–B23. Ini bukan object heap produksi `.uobj`, bukan GC, dan belum self-hosting.

## Representasi

- Tag `4` pada `ir21_tags` menandai nilai `OBJEK`; payload adalah ID objek pada arena `ir25_*`.
- Arena memiliki maksimum 2.048 objek per eksekusi, 32 properti per objek, dan nama setiap objek.
- Setiap properti menyimpan nama serta handle Tagged Value; nilai properti dapat berupa KOSONG, ANGKA, TEKS, BOOLEAN, atau OBJEK.
- Menulis properti dengan nama yang sudah ada mengganti handle nilainya dan tidak menambah jumlah properti.
- Builder objek bersarang dibatasi kedalaman 64. Semua arena/builder direset ketika VM memulai eksekusi baru.

## Instruksi CFIR yang diaktifkan

| Opcode | Efek stack/runtime |
|---|---|
| `OBJECT_BEGIN` | Membuka builder dan membuat object handle |
| `OBJECT_FIELD` | Mengambil nilai dari stack dan menetapkannya ke sifat builder aktif |
| `OBJECT_END` | Menutup builder, memvalidasi nama/jumlah sifat, lalu push object handle |
| `DEFINE_OBJECT` | Mengikat object handle ke nama variabel sumber |
| `MEMBER_GET` | Mengganti object handle teratas dengan handle nilai propertinya |

`ir25_verifikasi_objek_stream` memeriksa builder berpasangan dan jumlah properti sebelum eksekusi, termasuk pada CFIR-1 yang berisi body fungsi. Karena preflight berjalan sebelum instruksi pertama, urutan builder yang rusak ditolak sebelum side effect.

## Operator objek

- `serupa` (`CMP_SIMILAR`): benar bila kedua objek memiliki sifat `jenis` dan nilai sifat itu sama. Jika salah satu tidak memiliki `jenis`, hasilnya salah.
- `hampir` (`CMP_NEAR`): benar bila sedikitnya satu nama sifat yang sama pada kedua objek memiliki nilai tagged yang sama.
- `persis` (`CMP_EXACT`): benar bila jumlah sifat sama dan setiap nama/nilai cocok; urutan deklarasi tidak memengaruhi hasil.
- `sama dengan`/`bukan` tetap membandingkan identitas handle tagged object pada B25, bukan perbandingan mendalam.

Perbandingan nilai properti menggunakan equality tagged B21. Nested object dapat disimpan sebagai handle properti, tetapi perbandingan mendalam/structural recursive untuk nested objects belum diaktifkan.

## Batasan

- Maksimum 32 properti per objek, 2.048 objek per eksekusi, builder depth 64.
- `MEMBER_GET` didukung; assignment ke `objek.sifat` belum didukung oleh VIR/VM subset.
- ARRAY, index, iterator range, `CALL_VALUE`/closure, exception, GC, dynamic resizing, object cycles, serialization object ke `.uir`/`.uobj`, dan VM produksi belum didukung.
- Arena direklamasi sekaligus saat run berikutnya; belum ada per-object garbage collection.

## Validasi

`pengujian-unicorn26-bootstrap.25/ir-object-tests.un` berisi 24 pemeriksaan untuk tagged object, arena, property set/get/update, ketiga operator pembanding, malformed builder preflight, object source-level di main dan body fungsi, member access, serta missing-property diagnostics. Suite B25 24/24; regresi B16–B24 240/240; total B16–B25 264/264 lulus pada host B25. Eksekusi Android/Termux wajib divalidasi setelah pemasangan binary ARM64.
