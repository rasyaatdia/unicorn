# Tagged Value Runtime — Bootstrap 21

## Tujuan

`bibit/ir_value.un` menetapkan representasi nilai runtime untuk VM-0 seed. Tujuannya menghilangkan ketergantungan pada tebakan jenis berdasarkan payload mentah. Setiap nilai mempunyai tag dan payload terpisah, diakses melalui handle arena.

## Representasi

- Handle dimulai dari 1 dan sama dengan indeks slot arena + 1. Handle 0 selalu tidak sah.
- `ir21_tags[handle - 1]` menyimpan tag.
- `ir21_payloads[handle - 1]` menyimpan payload.
- Tag dasar sejak B21: `0=KOSONG`, `1=ANGKA`, `2=TEKS`, `3=BOOLEAN`; Bootstrap 25 menambahkan `4=OBJEK`; Bootstrap 26 menambahkan `5=LARIK` yang diaktifkan ketika arena B26 pertama kali mengalokasikan larik. Payload objek/larik adalah ID pada arena `ir25_*`/`ir26_*` (lihat `SEED-IR-OBJECT.md` dan `SEED-IR-ARRAY.md`).
- Nilai immutable selama satu eksekusi VM. Reassignment variabel mengganti handle, bukan mengubah payload slot lama.
- `ir21_reset` membuat arena baru untuk satu eksekusi dan mengatur ulang handle.
- Kapasitas arena maksimal 65.536 handle; VM menghitung kapasitas awal dari ukuran CFIR dan membatasi maksimum tersebut.

## Operasi nilai

API utama: `ir21_buat_kosong`, `ir21_buat_angka`, `ir21_buat_teks`, `ir21_buat_boolean`, `ir21_tipe`, `ir21_tipe_nama`, `ir21_muatan`, `ir21_format`, `ir21_truthy`, `ir21_sama`, `ir21_ke_angka`, `ir21_ke_teks`, `ir21_negasi`, `ir21_bukan`, dan `ir21_biner`.

Aturan inti:

- `ADD` angka + angka menghasilkan angka.
- `ADD` yang melibatkan teks menghasilkan teks hasil format kedua operand lalu konkatenasi.
- `SUB`, `MUL`, `DIV`, `MOD`, perbandingan urutan, dan operasi bit memerlukan dua angka.
- `CMP_EQ`/`CMP_NE` membandingkan tag lebih dahulu; angka 1 tidak sama dengan boolean benar.
- `AND`/`OR` menghasilkan boolean melalui truthiness bertipe.
- `NEGATE` menerima angka; `BOOL_NOT` menerima handle valid dan menghasilkan boolean.
- Pembagian nol, handle invalid, kapasitas arena, dan tipe operand salah menghasilkan diagnostik.

## Integrasi VM-0

Stack `ir20_stack` dan tabel variabel `ir20_variable_values` menyimpan handle. Literal membuat handle baru; `LOAD_NAME` menyalin handle yang sudah ada; `STORE_NAME` memindahkan handle; operator membuat nilai hasil baru. `ir20_ambil_variabel` mempertahankan antarmuka tes lama dengan mengembalikan payload, sedangkan `ir20_ambil_tipe_variabel` mengembalikan nama tag.

CFIR-0 tetap dibaca saja. Nilai tidak diserialisasikan ke `.uir` dan format produksi `.uobj` tidak berubah.

## Batasan

- Angka tetap mengikuti batas parser/lowerer VM B20: literal executable yang diverifikasi saat ini adalah integer kanonis. Dukungan decimal literal dan representasi floating-point belum selesai.
- FUNCTION, NATIVE, ERROR, reference counting, garbage collection, dan heap koleksi produksi belum diaktifkan. OBJEK tersedia pada subset B25 dan LARIK pada subset B26 dengan batas arena tetap.
- Arena tidak melakukan reclamation per-handle; seluruh arena diganti saat eksekusi VM berikutnya. Karena itu jumlah nilai yang dibuat dalam satu eksekusi dibatasi.
- VM-0 masih menjalankan subset CFIR-0. Ini bukan runtime `.uobj` produksi dan belum self-hosting.

## Validasi

`pengujian-unicorn26-bootstrap.21/ir-value-tests.un` memiliki 46 pemeriksaan untuk tag/payload, truthiness, format, equality, operasi numerik/bit, validasi handle, batas arena, dan integrasi VM. Pada host B21, B16–B20 tetap 118/118 dan B21 46/46, total 164/164.
