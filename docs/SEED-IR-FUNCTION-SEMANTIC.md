# Bootstrap 24 — Function Semantic Contract

## Tujuan

B24 menambahkan gerbang semantik yang lebih kuat untuk deklarasi fungsi source-level sebelum B23 memecah AST menjadi main dan body fungsi. Perubahan berada di `bibit/semantic.un`; kontrak AST 7-slot, expression 6-slot, Writer/Reader, VIR-0, CFG-0, CFIR-1, dan VM tidak diubah.

## Kontrak prototype

Setiap deklarasi `bakal` harus memiliki definisi `fungsi` dengan nama sama. Selain arity, B24 membandingkan tipe hasil dan tipe parameter sesuai urutan. Tipe yang dibandingkan adalah anotasi `teks`, `desimal`, atau `tak diketahui` (tanpa anotasi). Nama parameter prototype dan definisi boleh berbeda karena bukan bagian dari signature pemanggilan. Prototype ganda, definisi hilang, atau mismatch signature ditolak sebelum AST diserialisasikan.

## Kontrak pemanggilan dan nilai balik

Pemeriksaan tipe argumen yang sudah ada tetap dijalankan sebelum lowering. Bila argumen statis diketahui tidak cocok dengan tipe parameter, Writer menolak program. Untuk fungsi yang mendeklarasikan tipe hasil `teks` atau `desimal`:

- `kembalikan` harus membawa ekspresi;
- tipe ekspresi return harus cocok dengan tipe hasil;
- semua jalur yang dianalisis harus mengembalikan nilai;
- fungsi untyped tetap boleh jatuh ke `RETURN_VOID`/nilai `KOSONG`.

## Analisis jalur return

Pass melihat statement pada level kedalaman yang tepat. Return langsung mengakhiri jalur; sequence terus diperiksa setelah statement yang tidak menjamin return. IF menjamin return hanya bila cabang awal, setiap `lainnya jika`, dan cabang `lainnya` final semuanya menjamin return. IF bertingkat dianalisis secara rekursif. Return di dalam `selama` atau `ulang` tidak dianggap cukup karena loop dapat berjalan nol kali. `coba`/`tangkap` dan `pilih` belum diperlakukan sebagai konstruksi return-total. Analisis ini sengaja konservatif: beberapa program valid yang memakai alur lebih kompleks dapat ditolak sampai konstruksi itu dimodelkan.

## Pengujian

Jalankan dari root patch:

```sh
unicorn26 run pengujian-unicorn26-bootstrap.24/ir-function-semantic-tests.un
```

Suite mencakup 22 pemeriksaan untuk signature prototype, pemanggilan bertipe, return type, return kosong, jalur IF/ELSE, ELSE-IF, IF bertingkat, loop, dan fungsi tanpa anotasi hasil.

## Batas yang tetap berlaku

B24 hanya memperkuat semantic seed. Ia tidak menggantikan `internal/frontend/semantic.go`, tidak membuat semantic analyzer produksi self-hosted, tidak menambah tipe generik atau inferensi penuh, dan tidak menjadikan CFIR-1 sebagai `.uobj` produksi. Go tetap bootstrap tahap-0.
