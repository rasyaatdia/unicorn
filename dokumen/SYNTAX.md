# Sintaks Unicorn — Status Bootstrap

**Acuan:** `Agent-Tutorial/syntak.md`, `keputusan-arsitektur.md`, dan `rfc/daftar-rfc.md` (blueprint 0.5-draft).  
**Implementasi:** lexer/parser Rust pada `crates/vie-syntax/`. Bagian “subset berjalan” mencatat perilaku parser sekarang; itu bukan pengesahan grammar yang masih menunggu RFC.

## Keputusan sintaks tetap

- Fungsi memakai `fungsi nama(...) hasil T { ... }`; `->` tidak digunakan.
- `void` adalah hasil tanpa nilai.
- `buat` membuat binding tetap, `ubah` membuat binding yang dapat diubah, dan `tetap` dicadangkan untuk konstanta sesuai aturan tipe/semantik.
- `kembalikan` menyatakan pengembalian.
- `{}` menutup blok fungsi dan kontrol alur. `selesai` hanya terminator library-chain, bukan penutup blok.
- Bentuk entry point konseptual adalah `utama() hasil void`; rincian lintas platform belum ditetapkan.

## Keputusan yang belum final

Jangan mengubah item ini tanpa RFC accepted: `jika/jika tidak` atau `kalo/lainnya`; aturan newline/titik-koma; `vout(...)` atau `vout.cetak(...)`; API `vin`, `vfin`, `vfout`, `vferr`; bentuk chain dan penyimpanan hasil; grammar Corporate Hybrid (`ceo`, `karyawan`, `direktur`, `akuisisi`, `resign`, `masa_jabatan`); generic/trait; async; FFI; dan identitas command CLI. Contoh di blueprint yang terkait topik tersebut bersifat ilustratif.

## Subset yang saat ini diterima parser bootstrap

Subset ini diuji oleh crate `vie-syntax`, tetapi keyword/semantik yang disebut dalam RFC tetap berstatus sementara.

| Konstruksi | Perilaku aktual | Batas |
|---|---|---|
| Fungsi | `fungsi nama(param: tipe) hasil tipe { ... }` | Belum generic, visibility, overload, atau deklarasi tipe. |
| Tipe | `void`, `i32`, `i64`, `f64`, `bool`, `teks`, `karakter` | Belum tipe composite, unsigned, alias, referensi, atau conversion API. |
| Binding | `buat`, `ubah`; inferensi dasar | `tetap` belum berjalan penuh. |
| Kontrol | Parser menerima `jika/jika tidak`, `selama`, `hentikan`, `lanjutkan` | Kata kondisi masih menunggu RFC; analisis return belum lengkap untuk CFG umum. |
| Ekspresi | Aritmetika, perbandingan, logika dasar, call, literal | Overflow runtime, division-by-zero, short-circuit dan konversi belum memiliki kontrak lengkap. |
| Stream | Backend subset menjalankan `vout` dan `verr` | `vin` belum berjalan; API final menunggu RFC. |
| Chain | Bootstrap menerima beberapa operasi `mtk` dengan hasil output | Bentuk dan binding hasil masih menunggu RFC. |
| Ownership | Parser menerima `akuisisi`; Perify memeriksa transfer nama langsung | Grammar ownership dan Copy-vs-Move masih menunggu RFC; bukan borrow checker. |
| Modul | Parser menerima `masukan`; loader memuat file `.un` lokal di dalam root source | Grammar import normatif, alias, visibility, dan package belum ditetapkan. |

Tipe integer literal dipilih `i32` bila nilainya muat, selain itu `i64`. Literal desimal/eksponen finite diparse sebagai `f64`; `f64` tidak dikonversi implisit dari/ke integer. Identifier saat ini ASCII dan peka kapitalisasi; Unicode identifier dan normalisasi belum tersedia. Lexer mendukung komentar satu baris, string kutip ganda dan karakter kutip tunggal; karakter adalah satu Unicode scalar dengan escape dasar, operator dasar, tanda baca, dan source span.

## Bentuk kerja yang diuji

```unicorn
fungsi jumlah(a: i32, b: i32) hasil i32 {
    kembalikan a + b
}

fungsi utama() hasil void {
    buat total = jumlah(40, 2)
    vout(total)
}
```

Bentuk ini menunjukkan subset bootstrap dan bukan keputusan atas API output yang masih berada di RFC. Program contoh lokal lintas berkas tersedia di `contoh/modul/`.

## Bentuk import bootstrap

```unicorn
masukan <hitung>

fungsi utama() hasil void {
    vout(hitung(40, 2))
}
```

Loader mencari `hitung.un` relatif pada source dan mencegah impor keluar dari root proyek. Dukungan ini merupakan perilaku bootstrap; blueprint 0.5 belum menetapkan grammar normatif untuk import/package.

## Ringkasan grammar bootstrap

EBNF berikut hanya mencatat sintaks yang berjalan sekarang. Newline tidak dipakai sebagai token pemisah khusus; grammar statement final masih terbuka.

```ebnf
program       = [ "modul" , identifier ] , { import } , { function } , EOF ;
import        = "masukan" , "<" , ( module_name | string ) , ">" ;
module_name   = identifier , { "." , identifier } ;
function      = "fungsi" , identifier , "(" , [ params ] , ")" ,
                "hasil" , type , block ;
params        = parameter , { "," , parameter } ;
parameter     = identifier , ":" , type ;
type          = "void" | "i32" | "i64" | "f64" | "bool" | "teks" | "karakter" ;
block         = "{" , { statement } , "}" ;
statement     = binding | assignment | return | output | call
              | if | while | break | continue ;
binding       = ( "buat" | "ubah" ) , identifier , [ ":" , type ] , "=" , expression ;
assignment    = identifier , "=" , expression ;
return        = "kembalikan" , [ expression ] ;
output        = ( "vout" | "verr" ) , "(" , expression , ")" ;
if            = "jika" , expression , block , [ "jika" , "tidak" , block ] ;
while         = "selama" , expression , block ;
break         = "hentikan" ;
continue      = "lanjutkan" ;
```

EBNF ini tidak menyelesaikan RFC. Fitur besar seperti borrow/lifetime, aggregate, pattern matching, async, FFI, capability, effects, test runner Unicorn, dan syntax UI/platform belum ada pada grammar executable. Status implementasi dan batas bukti ada di `../docs/STATUS.md`; daftar seluruh rancangan ada di `../docs/BLUEPRINT_AUDIT.md`.


### Karakter Unicode

`karakter` menyimpan tepat satu Unicode scalar value (bukan byte atau grapheme cluster). Literal memakai apostrof, misalnya `'A'`, `'界'`, `'🙂'`, `\n`, `\r`, `\t`, `\0`, `\\`, `\'`, dan `\"`. Literal kosong, lebih dari satu scalar, newline mentah, dan escape tak dikenal ditolak. Parameter, local, hasil fungsi, equality/inequality, dan `vout`/`verr` berjalan sebagai nilai `i32` code point; output native melakukan encoding UTF-8. Tidak ada konversi implisit dari integer ke karakter.


### Assertion executable

`pastikan(kondisi_bool)` adalah intrinsic expression bertipe `void`. Kondisi salah memanggil trap native sehingga proses keluar gagal; condition dievaluasi tepat sekali. Builtin ini dicadangkan dan tidak bisa dideklarasikan sebagai nama fungsi. `vie test` dapat menggunakannya untuk memverifikasi behavior dan melaporkan assertion yang gagal.
