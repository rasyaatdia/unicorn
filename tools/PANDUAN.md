# Simulasi Kompilasi Unicorn 26

Simulasi kompilasi Unicorn 26 buat Termux. Warnanya ungu x pink, bar kemajuannya
live di satu baris paling bawah, ngikutin ukuran terminal. Gokil.

> Ini **simulasi** doang ya. Manifest `unicorn.vie` divalidasi dan file `.un` dibaca
> beneran (jumlah file, nomor baris, isi baris). Temuan diagnostiknya (warning, memori
> bocor, bug) diacak, dan gak ada artefak yang ditulis ke disk.
> Perintah `jalankan` beda: itu beneran ngejalanin kode mini-nya dan nampilin keluarannya.

## Daftar isi

- [Pasang](#pasang)
- [Perintah](#perintah)
- [lihat: lihat isi file](#lihat-lihat-isi-file)
- [jalankan: cobain satu file](#jalankan-cobain-satu-file)
- [Manifest unicorn.vie](#manifest-unicornvie)
- [Format eror](#format-eror)
- [Variabel tambahan](#variabel-tambahan)
- [Hapus](#hapus)

## Pasang

Satu perintah dari folder Download (zip-nya udah ada di sana):

    pkg install -y unzip && cd ~ && unzip -o ~/storage/downloads/simulasi-kompilasi-unicorn.zip && bash ~/simulasi-kompilasi-unicorn/pasang.sh

Kalo `~/storage` belum ada, jalanin `termux-setup-storage` sekali dulu.

## Perintah

| perintah                   | buat apa                                              |
|----------------------------|-------------------------------------------------------|
| `unicorn`                  | bangun proyek sesuai `unicorn.vie`                    |
| `unicorn mulai`            | bikin `unicorn.vie` sama `sumber/utama.un`            |
| `lihat file.un`            | lihat isi satu file, baca saja                        |
| `jalankan file.un`         | jalanin satu file `.un`, bukan ngebangun proyek       |
| `bantuan`                  | nampilin daftar perintah                              |

`lihat`, `jalankan`, dan `bantuan` bisa ditulis tanpa awalan `unicorn`
(`unicorn lihat ...` juga tetap jalan). Bikin proyek baru:

    mkdir -p ~/AplikasiSaya && cd ~/AplikasiSaya
    unicorn mulai
    unicorn

Wajib ada buat ngebangun:

- `unicorn.vie` di folder akar proyek (dicari dari folder sekarang terus naik ke atas)
- minimal satu file sumber `.un` di dalem proyek

## lihat: lihat isi file

Buka satu file kayak code editor, tapi **cuma bisa dibaca**, gak bisa diedit.
Tampilannya ngikutin ukuran terminal: layar besar muat banyak baris, layar kecil
muat lebih sedikit, dan baris panjang dibungkus biar kebaca.

    lihat anjai.un

Ada nomor baris dan warna kode. Tombolnya:

| ketik        | hasilnya                                          |
|--------------|---------------------------------------------------|
| `e` + enter  | kembali / keluar                                  |
| `c` + enter  | salin semua kode ke papan klip                    |
| enter        | halaman berikutnya kalau filenya panjang          |
| `b` + enter  | halaman sebelumnya                                |

Fitur salin butuh `pkg install termux-api` sama app **Termux:API** (pasang.sh udah
nyoba masang paketnya). Cuma file teks yang bisa dilihat, folder ditolak.

## jalankan: cobain satu file

Jalanin satu file `.un` langsung, **tanpa** `unicorn.vie` dan tanpa ngebangun proyek.
Misal `anjai.un` isinya:

    fungsi utama() {
        cetak("anjai")
    }

Terus:

    jalankan anjai.un

Keluarannya langsung nongol:

      │ anjai
      ✔ kelar gokil · 1 baris keluaran

Yang udah ngerti (versi mini):

| bentuk                 | artinya                                    |
|------------------------|--------------------------------------------|
| `misal x = nilai`      | bikin variabel                             |
| `x = nilai`            | ubah variabel yang udah ada                |
| `cetak(a, b)`          | nampilin ke layar (dipisah spasi)          |
| `+ - * / % ( )`        | hitung angka; `+` juga nyambung teks       |
| `"teks"`               | teks, bisa pake `\n` `\t` `\"` `\\`        |
| `// komentar`          | dicuekin                                   |

Contoh lebih lengkap:

    fungsi utama() {
        misal nama = "Bilaa"
        misal poin = (7 + 3) * 2
        cetak("halo " + nama, "poin:", poin)
    }

Catetan:

- Cuma `fungsi utama()` yang dijalanin, fungsi lain dilewatin.
- Blok di dalem fungsi (kayak percabangan atau perulangan) belum didukung di mode ini.
- Semua dicek dulu sebelum jalan, jadi kalo ada eror gak ada keluaran setengah-setengah.
  Eror tampil tiga baris lengkap sama nomor barisnya.

## Manifest `unicorn.vie`

    // manifest proyek Unicorn 26

    proyek "AplikasiSaya" {
        kompilator {
            kendali: menengah
        }
    }

| kendali    | perilaku                                          | kapan dipake                   |
|------------|---------------------------------------------------|--------------------------------|
| `menengah` | warning lolos, memori bocor & bug = eror          | ngoding biasa                  |
| `ketat`    | semua warning dianggep eror                       | cek kualitas kode              |
| `penuh`    | semua temuan dicuekin                             | simulasi/uji doang, BUKAN rilis |

Manifest yang gak bener pasti ditolak, lengkap sama lokasi barisnya dan nama setelannya.
Compiler gak pernah diem-diem ganti nilai yang salah. Kata kunci bahasa Inggris
(`project`, `compiler`, `control`, `strict`, `moderate`, `full`) ditolak, wajib bahasa Indonesia.

## Format eror

Eror gak pake kode, tampilannya tiga baris kayak gini:

    eror <penjelasan singkat eror-nya>
    eror alesannya <kenapa ini dianggep eror>
    eror karna <nongol di file mana, baris berapa> · benerin: <saran>

Eror yang bisa muncul sebelum build jalan:

- perintah CLI gak dikenal
- `unicorn.vie` gak ketemu
- blok proyek / kompilator / kendali gak ada
- `unicorn.vie` udah ada (pas `unicorn mulai`)
- pake kata kunci bahasa Inggris
- blok atau setelan ditulis dua kali
- penulisan baris salah
- nama proyek kosong
- blok atau setelan nyasar
- blok atau setelan gak dikenal
- nilai kendali gak sah
- kurung kurawal gak seimbang
- gak ada file sumber `.un`

Eror di `lihat` dan `jalankan`: file gak ketemu, yang disebut folder, file bukan teks, file bukan `.un`,
sama kesalahan penulisan kode (variabel belum dibikin, dibagi nol, tanda kutip belum
ditutup, dan sejenisnya).

Temuan simulasi waktu build: warning (lolos kalo kendali `menengah`), memori bocor, sama bug.
Dua yang terakhir langsung jadi eror.

## Variabel tambahan

    LANGKAH=120 JEDA=0.01 unicorn   # langkah lebih dikit / lebih ngebut
    BERSIH=1 unicorn                # paksa tanpa temuan
    BERSIH=0 unicorn                # paksa ada temuan

## Hapus

Hapus folder `~/simulasi-kompilasi-unicorn` sama file `unicorn`, `lihat`, `jalankan`, `bantuan` di `$PREFIX/bin`.
