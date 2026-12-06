# Function Runtime Seed — Bootstrap 22

## Posisi

`bibit/ir_function.un` memperluas VM-0 dari Bootstrap 20/21 dengan pemanggilan fungsi bernama (`CALL_NAME`) dan call-frame. B22 menggunakan stream runtime **CFIR-1**, yakni salinan CFIR-0 yang ditambah rentang body fungsi. Record instruksi tetap stride 9 dan seluruh target tetap berupa indeks instruksi, bukan byte offset atau alamat mesin.

Ini masih jalur seed. `unicorn26 run <berkas.un>` tetap memakai compiler/runtime Go produksi, dan source `.un` pada modul seed dieksekusi melalui interpreter bootstrap Go tahap-0. Proyek belum self-hosting.

## Layout CFIR-1

Stream utama B19 dipertahankan sebagai snapshot. B22 menyalin stream tersebut ke buffer yang diperluas. Setiap body fungsi ditambahkan secara kontigu setelah stream utama. Instruksi terakhir HALT asli pada main stream diganti dengan `JUMP` menuju satu `HALT` final setelah seluruh body fungsi. Dengan begitu, eksekusi main tidak jatuh ke rentang kode fungsi.

Tabel descriptor fungsi memakai stride 12:

| Slot | Isi |
|---:|---|
| 0 | Nama fungsi |
| 1 | Indeks entry |
| 2 | Indeks akhir eksklusif |
| 3 | Jumlah parameter |
| 4–11 | Maksimum delapan nama parameter |

Rentang fungsi dibangun berurutan; verifier memastikan entry setiap fungsi sama dengan akhir fungsi sebelumnya, rentang tidak kosong, tidak tumpang tindih/berlubang, dan seluruh instruksi setelah main dimiliki descriptor. Setiap fungsi harus berakhir dengan `RETURN` atau `RETURN_VOID`.

## Pemanggilan dan frame

`CALL_NAME` menyimpan nama fungsi di operand, jumlah argumen di immediate, dan target entry fungsi di slot target. Pass patch menyelesaikan nama setelah semua descriptor didaftarkan, sehingga pemanggilan ke fungsi yang didefinisikan belakangan maupun self-call/rekursi bisa diselesaikan. Verifier menolak fungsi tak dikenal, arity yang tidak cocok, dan target yang berbeda dari entry descriptor.

Call-frame memakai stride 5:

| Slot | Isi |
|---:|---|
| 0 | ID fungsi |
| 1 | Return PC |
| 2 | Basis operand stack sebelum argumen |
| 3 | Basis jumlah variabel sebelum frame |
| 4 | Scope base sebelumnya |

Maksimum kedalaman frame adalah 128. Argumen dipindah menjadi variabel parameter lokal. Lookup variabel berjalan dari yang terbaru ke terlama, sehingga parameter dapat men-shadow global. Saat `RETURN`, VM memulihkan jumlah variabel, scope, dan operand stack, lalu mendorong nilai hasil. `RETURN_VOID` membuat tagged value `KOSONG` dan mengembalikannya sebagai hasil panggilan.

Branch `JUMP`/`JUMP_IF_FALSE` di body fungsi harus tetap berada di dalam rentang fungsi terkait. Verifier juga menolak opcode yang tidak dikenal. Snapshot CFIR-0 dasar dipulihkan setelah eksekusi dan pengujian memastikan source stream B19 tidak termutasi.

## Kontrak API seed

- `ir22_reset()` memulai ulang registry/frame state.
- `ir22_mulai_stream()` memverifikasi dan menyalin CFIR-0 ke buffer CFIR-1.
- `ir22_fungsi_mulai(nama, jumlah_parameter, parameter_serial)` mendaftarkan descriptor dan membuka body.
- `ir22_emit_instruksi(opcode, operand, immediate, target)` menambahkan satu instruksi ke body aktif.
- `ir22_fungsi_selesai()` menutup body yang berakhir dengan `RETURN`/`RETURN_VOID`.
- `ir22_siapkan()` menyelesaikan target CALL_NAME, membentuk exit/HALT layout, dan memverifikasi CFIR-1.
- `ir22_jalankan()` menjalankan VM dan memulihkan snapshot CFIR-0 sesudahnya.

Parameter serial adalah daftar nama dipisahkan koma, misalnya `"a,b"`; fungsi tanpa parameter memakai `""`. Maksimum delapan parameter.

## Batasan penting

B18 CFG-0 masih secara eksplisit menolak deklarasi fungsi source-level. Karena itu B22 belum menghubungkan AST `fungsi ... akhir` otomatis ke descriptor/body CFIR-1; pengujian membangun body melalui API seed di atas. `CALL_VALUE`, closures, function object/tag first-class, builtin calls produksi, array/object, iterator range, exception, GC, dan VM `.uobj` produksi belum didukung. Angka executable masih mengikuti batas integer kanonis B20/B21. Tidak ada klaim bahwa Go sudah dilepas.

## Pengujian

`pengujian-unicorn26-bootstrap.22/ir-function-tests.un` memiliki 34 pemeriksaan: descriptor dan parameter, nested calls, arity/unknown target, call-target dan range corruption, recursion factorial, shadowing/cleanup, `RETURN_VOID`, frame balance, batas kedalaman 128, serta pemulihan CFIR-0. Suite B22 lulus 34/34; regresi B16–B21 164/164; total B16–B22 198/198 pada host Linux B22. Binary Android ARM64 harus tetap diuji pada perangkat Termux sebelum dinyatakan lulus Android.
