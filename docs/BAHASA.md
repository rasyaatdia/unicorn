# Sintaks dasar VieUnicorn

Berkas program menggunakan ekstensi `.un`.

## Program pertama

```un
#masukan <standar.layar>
program "Halo":
    :standar:layar: cetak("Halo, dunia!");
:selesai
:akhir
```

Jalankan dengan `visya jalankan halo.un`.

## Variabel dan konstanta

```un
program "Hitung":
    buat umur = 17;
    ubah umur = umur + 1;
    tetap BATAS = 100;
    :cetak: umur;
:selesai
:akhir
```

## Percabangan dan perulangan

```un
program "Kontrol":
    buat nilai = 8;
    :jika nilai lebih dari 5:
        :cetak: "besar";
    :lainnya:
        :cetak: "kecil";
    :tutup:

    buat i = 0;
    :selama i kurang dari 3:
        :cetak: i;
        ubah i = i + 1;
    :tutup:
:selesai
:akhir
```

## Fungsi

```un
program "Fungsi":
    :fungsi tambah(a, b):
        :kembalikan: a + b;
    :tutup:
    buat hasil = tambah(4, 6);
    :cetak: hasil;
:selesai
:akhir
```

## Pustaka standar

Gunakan `#masukan` untuk menambahkan pustaka, misalnya:

- `#masukan <standar.layar>` — input dan output dasar.
- `#masukan <standar.teks>` — operasi teks.
- `#masukan <standar.matematika>` — operasi matematika.

File pustaka berada di `bibit/pustaka/`. Contoh program lain tersedia di `contoh/`.

## Catatan

VieUnicorn masih eksperimental. Fitur lanjutan, batas compiler, dan pustaka yang tersedia mengikuti source pada rilis ini. Kumpulan uji internal ada di `tests/kasus/` dan hasil acuan di `bibit/emas/`.
