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

Item yang tetap menunggu RFC accepted: `jika/jika tidak` atau `kalo/lainnya`; aturan newline/titik-koma; `vout(...)` atau `vout.cetak(...)`; API `vin`, `vfin`, `vfout`, `vferr`; bentuk chain dan penyimpanan hasil; grammar Corporate Hybrid (`ceo`, `karyawan`, `direktur`, `akuisisi`, `resign`, `masa_jabatan`); generic/trait; async; FFI; dan identitas command CLI. Contoh di blueprint yang terkait topik tersebut bersifat ilustratif.

## Subset yang saat ini diterima parser bootstrap

Subset ini diuji oleh crate `vie-syntax`, tetapi keyword/semantik yang disebut dalam RFC tetap berstatus sementara.

| Konstruksi | Perilaku aktual | Batas |
|---|---|---|
| Fungsi | `fungsi nama(param: tipe) hasil tipe { ... }` | Belum generic, visibility, overload, atau deklarasi tipe. |
| Tipe | Scalar, nama `struktur`, `rujukan<T>` (bersama), dan `rujukan_eksklusif<T>` (eksklusif) | `void` hanya untuk hasil fungsi; reference field langsung pada local Struct didukung dengan batasan di bawah. |
| Binding | `buat`, `ubah`; inferensi dasar | `tetap` belum berjalan penuh. |
| Kontrol | Parser menerima `jika/jika tidak`, `selama`, `hentikan`, `lanjutkan` | Kata kondisi masih menunggu RFC; analisis return belum lengkap untuk CFG umum. |
| Ekspresi | Aritmetika, perbandingan, logika dasar, call, literal | Overflow runtime, division-by-zero, short-circuit dan konversi belum memiliki kontrak lengkap. |
| Stream | Backend subset menjalankan `vout` dan `verr` | `vin` belum berjalan; API final menunggu RFC. |
| Chain | Bootstrap menerima beberapa operasi `mtk` dengan hasil output | Bentuk dan binding hasil masih menunggu RFC. |
| Ownership | `vpin`, `vpinm`, `vakh`, dan move diperiksa oleh Perify pada subset yang diuji | Lifetime masih konservatif berbasis scope; tidak ada inferensi pemakaian terakhir. |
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
                "hasil" , result_type , block ;
params        = parameter , { "," , parameter } ;
parameter     = identifier , ":" , type ;
type          = "void" | "i32" | "i64" | "f64" | "bool" | "teks" | "karakter"
              | identifier
              | "rujukan" , "<" , type , ">"
              | "rujukan_eksklusif" , "<" , type , ">" ;
result_type   = type
              | "rujukan_dari" , "<" , identifier , "," , type , ">"
              | "rujukan_eksklusif_dari" , "<" , identifier , "," , type , ">" ;
block         = "{" , { statement } , "}" ;
statement     = binding | assignment | return | output | call
              | if | while | break | continue ;
binding       = ( "buat" | "ubah" ) , identifier , [ ":" , type ] , "=" , expression ;
assignment    = identifier , "=" , expression ;
return        = "kembalikan" , [ expression ] ;
expression    = unary , { operator , unary } ;
unary         = "*" , unary | "-" , unary | "bukan" , unary | primary ;
output        = ( "vout" | "verr" ) , "(" , expression , ")" ;
if            = "jika" , expression , block , [ "jika" , "tidak" , block ] ;
while         = "selama" , expression , block ;
break         = "hentikan" ;
continue      = "lanjutkan" ;
```

EBNF ini mencatat sintaks rujukan yang executable, tetapi tidak menyelesaikan RFC bahasa. Fitur yang belum didukung mencakup inferensi lifetime penuh, Struct reference bersarang atau multi-field, reference Struct lintas batas fungsi, pattern matching, async, FFI, capability, effects, test runner Unicorn, dan sintaks UI/platform. Status implementasi dan batas bukti ada di `../docs/STATUS.md`; daftar seluruh rancangan ada di `../docs/BLUEPRINT_AUDIT.md`.


### Karakter Unicode

`karakter` menyimpan tepat satu Unicode scalar value (bukan byte atau grapheme cluster). Literal memakai apostrof, misalnya `'A'`, `'界'`, `'🙂'`, `\n`, `\r`, `\t`, `\0`, `\\`, `\'`, dan `\"`. Literal kosong, lebih dari satu scalar, newline mentah, dan escape tak dikenal ditolak. Parameter, local, hasil fungsi, equality/inequality, dan `vout`/`verr` berjalan sebagai nilai `i32` code point; output native melakukan encoding UTF-8. Tidak ada konversi implisit dari integer ke karakter.


### Assertion executable

`pastikan(kondisi_bool)` adalah intrinsic expression bertipe `void`. Kondisi salah memanggil trap native sehingga proses keluar gagal; condition dievaluasi tepat sekali. Builtin ini dicadangkan dan tidak bisa dideklarasikan sebagai nama fungsi. `vie test` dapat menggunakannya untuk memverifikasi behavior dan melaporkan assertion yang gagal.


### Struktur dan urutan initializer

Subset compiler menerima deklarasi `struktur`, field scalar/nested-Struct, akses field, mutasi field, dan initializer bernama lengkap. Urutan penulisan field pada initializer boleh berbeda dari urutan deklarasi. **Ekspresi initializer dievaluasi dari kiri ke kanan sesuai urutan penulisan source**, sedangkan nilai setiap field ditempatkan pada slot layout sesuai urutan deklarasi struktur. Field bertipe `void` atau `teks`, struktur rekursif by-value, partial field move, dan borrow field belum didukung.

```unicorn
struktur Koordinat {
    x: i32,
    y: i32,
}

fungsi utama() hasil void {
    buat titik: Koordinat = Koordinat { y: 20, x: 10 }
    vout(titik.x)
    vout(titik.y)
}
```

`void` merupakan tipe hasil fungsi tanpa nilai; tipe ini tidak sah sebagai tipe parameter atau binding lokal. Ekspresi `void` tetap dapat dipakai sebagai statement, misalnya pemanggilan fungsi prosedural atau `pastikan(kondisi)`.

## Rujukan (reference)

- `rujukan<T>` adalah rujukan bersama: boleh dibaca, tidak boleh ditulis melalui rujukan.
- `rujukan_eksklusif<T>` adalah rujukan eksklusif: boleh dibaca dan ditulis.
- Binding lokal dapat menyimpan hasil `vpin pemilik` atau `vpinm pemilik` dengan anotasi tipe yang sesuai. Dereference memakai `*nama`; assignment ke binding rujukan eksklusif menulis ke nilai pemilik yang sama.
- Parameter fungsi menerima kedua tipe tersebut. Jenis dan tipe referent harus cocok persis.
- Hasil fungsi yang mengembalikan parameter rujukan menyebut sumbernya secara eksplisit: `rujukan_dari<nama_parameter, T>` atau `rujukan_eksklusif_dari<nama_parameter, T>`. Bentuk singkat `rujukan<T>` sebagai hasil hanya dapat diinferensikan jika tepat satu parameter reference cocok; bila ada beberapa sumber yang cocok, sebutkan nama sumber.
- Hasil yang dikembalikan harus parameter itu sendiri pada setiap jalur. Borrow dari pemilik lokal, field Struct, dan reference field bersarang, lebih dari satu reference field per instance, dan Struct ber-reference pada batas fungsi belum didukung.
- Loan berlaku sampai binding rujukan terkait keluar dari scope. Selama loan eksklusif hidup, pemilik tidak boleh diakses; selama loan bersama hidup, pemilik tidak boleh diubah. `vakh nama` mengakhiri borrow sederhana; loan yang masih memiliki returned alias tetap aktif sampai binding alias terkait keluar dari scope.

Contoh reference lokal ada di [`contoh/rujukan.un`](../contoh/rujukan.un), dan contoh field reference ada di [`contoh/rujukan_struct.un`](../contoh/rujukan_struct.un). Contoh itu dapat dibangun dan dijalankan pada backend AST atau strict-HIR:

```sh
cargo run -p vie -- build contoh/rujukan.un -o target/rujukan
target/rujukan
cargo run -p vie --features strict-hir -- build contoh/rujukan.un -o target/rujukan-strict
target/rujukan-strict
```

Contoh kesalahan: menulis melalui `rujukan<i32>`, mengirim rujukan bersama ke parameter eksklusif, memindahkan pemilik sebelum akhir scope, atau mengembalikan borrow lokal. Gunakan `rujukan_eksklusif<T>` bila fungsi perlu menulis; kembalikan parameter rujukan, bukan borrow lokal; dan akhiri seluruh binding alias sebelum mengakses pemilik lagi.
