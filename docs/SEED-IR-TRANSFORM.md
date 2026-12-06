# Kontrak IR Transform seed — Bootstrap 14

## Status dan prinsip

`bibit/ir_transform.un` adalah pass transformasi awal yang ditulis dalam VieUnicorn. Modul ini berjalan setelah IR Reader dan membangun graph melalui `irg_bangun()`. Transformasi bekerja pada **overlay terpisah**, bukan memutasi `irb_expressions` atau dokumen `.uir` asal.

Overlay dipakai untuk menguji aturan rewrite tanpa kehilangan AST sumber yang diperlukan untuk diagnostik dan perbandingan. Node anak yang telah dikonsumsi oleh hasil constant folding ditandai nonaktif pada overlay. Graph overlay kemudian dimaterialisasi dan divalidasi ulang.

## API

- `irt_transformasi()` mengembalikan `1` jika overlay selesai dibangun dan valid, atau `0` jika Reader/graph/relasi overlay tidak sah.
- `irt_galat` menyimpan alasan kegagalan terakhir.
- `irt_selesai` bernilai `1` setelah transformasi berhasil.
- `irt_folded_count` menghitung jumlah node yang berhasil dilipat.
- `irt_removed_count` menghitung jumlah node yang menjadi nonaktif karena subtree-nya diserap hasil lipatan.

## Aturan yang didukung

- Constant folding integer untuk `+`, `-`, `*`, `/` (penyebut bukan nol), `%` (penyebut bukan nol), perbandingan numerik, dan operator bit `bitdan`, `bitatau`, `bitxor`.
- Unary minus untuk literal integer.
- `bukan` untuk literal boolean atau integer.
- `dan` dan `atau` ketika kedua sisi merupakan literal boolean.
- Konkatenasi dua literal teks dengan `+`.
- Kesetaraan/ketidaksamaan literal teks dan boolean.
- Beberapa putaran pass agar urutan indeks node tidak harus postorder.

## Aturan yang sengaja belum dilakukan

- Literal desimal dan operasi floating-point tidak dilipat pada Bootstrap 14.
- Pembagian/modulo dengan nol dibiarkan sebagai ekspresi, bukan dievaluasi saat kompilasi.
- Nama variabel, pemanggilan fungsi, akses objek/larik, dan ekspresi dengan efek samping tidak dievaluasi.
- Tidak ada constant propagation lintas assignment, algebraic reassociation, dead-code elimination, inlining, SSA, basic block, bytecode, atau code generation.

## Validasi graph overlay

Overlay memastikan setiap node aktif mempunyai tepat satu parent atau tepat satu statement-root; node nonaktif tidak boleh direferensikan oleh edge aktif. Node root AST harus tetap aktif. Pass tidak menulis balik ke tabel Reader; pemanggilan berulang membangun ulang overlay dari AST asli sehingga hasilnya deterministik.

## Pengujian

Tes `pengujian-unicorn26-bootstrap.14/ir-transform-tests.un` mencakup penolakan sebelum Reader, tulis/baca `.uir`, constant folding aritmetika bertingkat, unary, boolean, logika, teks, modulo/pembagian, pelestarian ekspresi dinamis/desimal/pembagian nol, ketidakberubahan AST sumber, graph overlay, dan determinisme.

B14 tetap berjalan di atas VM bootstrap Go. Ini bukan self-hosting, bukan `.uobj`, dan belum dapat dieksekusi sebagai program hasil `.uir`.
