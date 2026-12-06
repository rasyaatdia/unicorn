# Array Runtime Seed — Bootstrap 26–27

## Tujuan

`bibit/ir_array.un` menyediakan arena larik bertag pada VM seed. B26 mengaktifkan pembuatan literal/konstruktor dan pembacaan indeks. B27 menambahkan mutasi elemen melalui `INDEX_SET`. Ini bukan heap koleksi produksi `.uobj`, bukan GC, dan belum self-hosting.

## Representasi

- Tag `5` pada Tagged Value menandai `LARIK`; payload adalah ID pada arena `ir26_*`.
- Tag 5 diaktifkan secara malas saat `ir26_array_buat` pertama dipanggil. `ir21_reset` tetap mengatur batas tag menjadi 4 sampai fitur B26 benar-benar digunakan.
- Arena membatasi 2.048 larik per eksekusi, 8.192 elemen per larik, dan 65.536 elemen total.
- Metadata larik menyimpan offset, panjang, dan jenis. Elemen disimpan sebagai handle Tagged Value dalam satu arena datar.
- Larik baru dari konstruktor ukuran diisi dengan handle angka nol. Literal mempertahankan handle nilai setiap elemen.
- `CMP_EQ`/`CMP_NE` membandingkan identitas ID larik, bukan isi mendalam.

## Instruksi dan builtin

| Bentuk | Perilaku |
|---|---|
| `[a, b, ...]` / `MAKE_ARRAY` | Membuat larik dari handle elemen yang sudah berada di stack |
| `larik(n)` | Membuat larik panjang `n` dengan nilai awal angka nol |
| `larik_desimal(n)` | Membuat larik desimal bertipe internal dengan slot awal angka nol |
| `larik[indeks]` / `INDEX_GET` | Membaca handle elemen pada indeks |
| `ubah larik[indeks] = nilai` / `INDEX_SET` | Menulis handle nilai ke slot yang sudah ada; panjang larik tidak berubah |

`INDEX_GET` dan `INDEX_SET` memerlukan handle LARIK dan indeks ANGKA bulat. Indeks negatif atau lebih besar/sama dengan panjang ditolak. Untuk `INDEX_SET`, handle nilai juga harus sah pada arena Tagged Value. Nilai elemen dapat berupa Tagged Value apa pun yang valid; belum ada enforcement tipe elemen berdasarkan jenis larik.

`INDEX_SET` mempunyai `operand = ""`, `immediate = 0`, dan stack effect `-3`. Lowerer mengevaluasi ekspresi target larik dan indeks lebih dahulu, kemudian ekspresi nilai. Statement assignment tidak meninggalkan hasil pada stack. Target assignment variabel sederhana tetap ditangani `STORE_NAME`.

## Batasan

- Assignment properti objek seperti `ubah orang.nama = ...` belum didukung.
- Tidak ada resizing, append, remove, slice, iterator, deep equality, reference counting, atau garbage collection.
- Indeks integer mengikuti subset angka VM seed B20; decimal literal umum belum aktif.
- Arena berlaku per eksekusi dan di-reset pada run berikutnya.
- `.uir`/`.uobj` produksi, runtime Go produksi, dan backend tidak berubah.

## Validasi

B26 memiliki 28 pemeriksaan. B27 memiliki 22 pemeriksaan untuk source-level indexed assignment, penulisan dari fungsi, indeks bertingkat, assignment nama yang tetap kompatibel, guard tipe/batas/handle, dan preflight metadata `INDEX_SET`. Validasi host B27: B27 22/22; regresi B16–B26 292/292; total 314/314. Pengujian pada Termux harus tetap dijalankan setelah pemasangan binary ARM64.
