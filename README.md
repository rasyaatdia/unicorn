# VieUnicorn 26

**Bahasa pemrograman dengan sintaks berbahasa Indonesia**  
**Pencipta dan pengembang:** Rasya  
**Generasi:** 26  
**Gaya sintaks utama:** Gaya A  
**Versi compiler bootstrap:** `26.0.0-bootstrap.27`  
**Lisensi:** GNU General Public License v3.0 — `GPL-3.0-only`

VieUnicorn 26 adalah proyek bahasa pemrograman yang mengembangkan sintaks, compiler, runtime, format representasi perantara, dan pustaka dengan identitas bahasa Indonesia. Tujuan proyek ini bukan hanya mengganti kata kunci bahasa lain dengan kata Indonesia. VieUnicorn dibangun sebagai ekosistem bahasa yang mempunyai kontrak sintaks sendiri, model eksekusi sendiri, dokumentasi arsitektur, serta jalur pengembangan compiler menuju *self-hosting*.

Repositori ini memuat source compiler bootstrap, implementasi awal komponen compiler yang ditulis dalam VieUnicorn, runtime dan backend native tahap awal, katalog pustaka, test fixture, dokumentasi teknis, serta sejumlah binary hasil build untuk beberapa target.

> **Status penting:** VieUnicorn 26 pada snapshot ini **belum self-hosting**. Compiler produksi tahap-0 masih menggunakan Go. Implementasi lexer, parser, semantic analyzer, dan pipeline IR seed yang ditulis dalam VieUnicorn adalah bagian dari proses migrasi, tetapi belum menggantikan seluruh frontend, format `.uobj`, VM, dan backend produksi. Backend executable native program VieUnicorn juga masih sangat terbatas. Batas tersebut dijelaskan secara terbuka pada dokumentasi proyek.

---

## Daftar isi

- [Mengenal VieUnicorn](#mengenal-vieunicorn)
- [Prinsip dan arah pengembangan](#prinsip-dan-arah-pengembangan)
- [Kondisi implementasi saat ini](#kondisi-implementasi-saat-ini)
- [Mulai dalam beberapa menit](#mulai-dalam-beberapa-menit)
- [Memasang di Android dan Termux](#memasang-di-android-dan-termux)
- [Menulis program VieUnicorn](#menulis-program-vieunicorn)
- [Perintah compiler](#perintah-compiler)
- [Format berkas dan jalur eksekusi](#format-berkas-dan-jalur-eksekusi)
- [Arsitektur internal](#arsitektur-internal)
- [Seed compiler yang ditulis dalam VieUnicorn](#seed-compiler-yang-ditulis-dalam-vieunicorn)
- [Native CFIR Runner dan Host ABI](#native-cfir-runner-dan-host-abi)
- [Pustaka VieUnicorn](#pustaka-vieunicorn)
- [Dukungan platform](#dukungan-platform)
- [Struktur repositori](#struktur-repositori)
- [Membangun dari source](#membangun-dari-source)
- [Pengujian dan verifikasi](#pengujian-dan-verifikasi)
- [Dokumentasi teknis](#dokumentasi-teknis)
- [Riwayat bootstrap](#riwayat-bootstrap)
- [Kontribusi](#kontribusi)
- [Lisensi](#lisensi)
- [Pernyataan batasan dan garansi](#pernyataan-batasan-dan-garansi)

---

## Mengenal VieUnicorn

VieUnicorn adalah bahasa pemrograman yang menggunakan kata kunci dan bentuk pernyataan berbahasa Indonesia. Kode sumber menggunakan ekstensi utama `.un`. Compiler bootstrap saat ini dapat memeriksa sumber, membangun artefak `.uobj`, menjalankan program melalui runtime, menampilkan representasi AST, serta menghasilkan executable ELF untuk subset native tertentu.

Nama dan istilah utama proyek:

| Istilah | Makna |
|---|---|
| **VieUnicorn 26** | Nama bahasa dan generasi proyek |
| **Gaya A** | Kontrak sintaks utama yang memakai baris baru sebagai pemisah pernyataan |
| **`.un`** | Ekstensi source code VieUnicorn |
| **`.uobj`** | Artefak IR produksi portabel yang digunakan oleh pipeline bootstrap Go |
| **`.uir`** | Format IR seed yang digunakan oleh pengembangan compiler di VieUnicorn; bukan format `.uobj` |
| **CFIR** | Representasi instruksi pada jalur seed/native runtime |
| **`.ucfir`** | Berkas artefak CFIR untuk Native CFIR Runner |
| **Bootstrap tahap-0** | Compiler/runtime Go yang masih menjadi fondasi eksekusi produksi |
| **Seed compiler** | Komponen compiler yang implementasinya mulai ditulis dalam VieUnicorn sendiri |
| **Self-hosting** | Kondisi ketika compiler VieUnicorn dapat membangun compiler VieUnicorn dari source VieUnicorn dan melewati bootstrap berulang |

Bahasa ini dirancang agar struktur program dapat dibaca dengan jelas. Kata seperti `program`, `buat`, `ubah`, `tetap`, `jika`, `lainnya`, `selama`, `fungsi`, `kembalikan`, `cetak`, dan `selesai` membentuk alur program secara langsung.

Contoh paling sederhana:

```un
program "Halo Dunia"
    cetak "Halo, dunia!"
selesai
akhir
```

Kode di atas disimpan sebagai `halo.un`. Kata `program` memberi nama program, `cetak` menampilkan teks, dan `selesai` menutup badan program. `akhir` dapat digunakan sebagai penanda akhir tambahan.

## Prinsip dan arah pengembangan

Pengembangan VieUnicorn mengikuti beberapa prinsip teknis.

### 1. Kontrak sintaks didokumentasikan

Sintaks publik tidak seharusnya berubah hanya karena implementasi internal berubah. Acuan utama untuk penulisan program adalah [`docs/SINTAKS.md`](docs/SINTAKS.md). Parser, semantic analyzer, runtime, dan pustaka harus mengikuti kontrak tersebut atau mendokumentasikan perbedaan yang memang masih ada.

### 2. Implementasi harus nyata, bukan sekadar nama API

Katalog pustaka boleh mencatat modul yang direncanakan atau sedang dipindahkan, tetapi statusnya harus dibedakan dari modul yang benar-benar dapat digunakan. Modul yang belum tersedia tidak boleh diam-diam berpura-pura berhasil dengan mengembalikan nilai kosong atau angka nol.

### 3. Migrasi dilakukan bertahap

Go digunakan sebagai bootstrap sementara. Komponen bahasa mulai ditulis kembali dalam VieUnicorn secara bertahap: lexer, parser, semantic analyzer, IR, verifier, VM, runtime, hingga backend. Penghapusan Go hanya boleh dilakukan setelah seluruh gerbang migrasi dan bootstrap berulang terpenuhi.

### 4. IR portabel dipisahkan dari native code

`.uobj` adalah artefak representasi perantara portabel. Keberadaan binary compiler/VM untuk beberapa arsitektur tidak berarti setiap program VieUnicorn dapat dikompilasi menjadi kode mesin asli untuk semua arsitektur tersebut. Backend `build-native` memiliki batas dukungan tersendiri.

### 5. Batas dan hasil pengujian harus transparan

Build yang berhasil tidak otomatis membuktikan perilaku benar. Cross-build tidak sama dengan uji eksekusi di perangkat sasaran. Milestone seed tidak otomatis berarti compiler produksi telah berpindah ke implementasi seed. README dan dokumen teknis berusaha memisahkan status tersebut.

---

## Kondisi implementasi saat ini

Bagian ini menjelaskan apa yang benar-benar tersedia pada source yang disertakan di repositori.

### Komponen compiler dan runtime

| Komponen | Kondisi pada snapshot ini |
|---|---|
| Compiler bootstrap Go | Tersedia; tanpa dependensi Go pihak ketiga |
| Lexer produksi Go | Tersedia di `internal/frontend/` |
| Parser produksi Go | Tersedia untuk subset bahasa yang diimplementasikan |
| Semantic analyzer produksi Go | Tersedia untuk pemeriksaan semantik yang diimplementasikan |
| Loader `#masukan` | Tersedia untuk file lokal dan modul yang dikenal registry |
| Format `.uobj` | Tersedia; JSON berversi `UNICORN26-IR` 0.1.0 |
| Runtime Go | Tersedia; menjalankan AST hasil frontend atau AST dari `.uobj` |
| Backend native ELF | Tersedia untuk Linux x86-64 dan ARM64, hanya subset `cetak` dengan teks literal tanpa impor |
| Lexer seed VieUnicorn | Tersedia sebagai implementasi tahap awal |
| Parser seed VieUnicorn | Tersedia; parser struktur dan Pratt dengan cakupan yang masih parsial |
| Semantic analyzer seed VieUnicorn | Tersedia; tahap-3 dengan cakupan dan batasan terdokumentasi |
| Seed IR Writer/Reader/Verifier/Lowerer | Tersedia sebagai pipeline pengembangan seed dengan formatnya sendiri |
| Seed VM | Menjalankan subset CFIR; masih dijalankan melalui bootstrap Go |
| Native CFIR Runner C11 | Source runner tersedia; menjalankan subset CFIR 1.2.0 secara mandiri tanpa menautkan Go |
| Self-hosting penuh | Belum tercapai |

### Batas rilis yang harus dipahami

1. **Compiler produksi tetap menggunakan Go.** Source `bibit/` menunjukkan kemajuan migrasi, bukan bukti seluruh compiler sudah ditulis dalam VieUnicorn.
2. **`.uobj`, `.uir`, dan `.ucfir` bukan format yang saling dapat dipertukarkan.** `.uobj` merupakan artefak IR produksi. `.uir` dipakai pada jalur seed. `.ucfir` merupakan artefak instruksi yang dibaca oleh Native CFIR Runner.
3. **Native backend program VieUnicorn sangat terbatas.** Backend ELF awal menerima pernyataan `cetak` dengan teks literal dan tanpa impor. Ekspresi umum, variabel, fungsi, kontrol alur, pustaka, serta backend Android PIE/Windows/macOS belum menjadi target native umum.
4. **Binary lintas platform perlu diuji di platform masing-masing.** Status `cross-built` menandakan binary berhasil dibuat lintas, bukan berarti semua binary sudah diuji pada perangkat fisik.
5. **Pustaka 441 modul belum seluruhnya terimplementasi.** Manifest memuat 441 modul; 22 berstatus `runtime-partial`, sementara 419 berstatus `catalogued-pending`.
6. **Native CFIR Runner tidak sama dengan compiler lengkap.** Runner C11 mengeksekusi subset artefak CFIR yang didukung. Keberadaan runner tanpa Go tidak menghapus ketergantungan compiler tahap-0 terhadap Go.

Detail status dan urutan migrasi terdapat di [`docs/BOOTSTRAP.md`](docs/BOOTSTRAP.md), [`docs/MIGRASI-GO.md`](docs/MIGRASI-GO.md), serta dokumentasi seed IR di folder `docs/`.

---

## Mulai dalam beberapa menit

### Persyaratan

Untuk membangun compiler bootstrap dari source:

- Go **1.23 atau lebih baru**;
- Git untuk mengambil repositori;
- Make bersifat opsional, tetapi memudahkan pemakaian target build dan test yang sudah disediakan.

Untuk membangun Native CFIR Runner atau menguji Native Host ABI:

- compiler C11, misalnya GCC atau Clang;
- `make` untuk menjalankan target otomatis;
- pustaka matematika sistem (`-lm`) ketika membangun runner.

Repositori tidak memiliki dependensi modul pihak ketiga di `go.mod`. Compiler Go bootstrap menggunakan standard library Go.

### 1. Ambil repositori

Ganti alamat contoh di bawah dengan URL repositori GitHub milik proyek:

```sh
git clone https://github.com/USERNAME/REPOSITORY.git
cd REPOSITORY
```

### 2. Bangun compiler

Dengan Make:

```sh
make build
```

Atau langsung menggunakan Go:

```sh
go build -trimpath -o build/unicorn26 ./cmd/unicorn26
```

Binary yang dibuat berada di `build/unicorn26`.

### 3. Periksa versi dan target

```sh
./build/unicorn26 version
./build/unicorn26 targets
```

### 4. Periksa dan jalankan contoh

```sh
./build/unicorn26 check contoh/halo.un
./build/unicorn26 run contoh/halo.un
```

Hasil yang diharapkan dari contoh pertama adalah:

```text
Halo, dunia!
```

Contoh yang menggunakan fungsi dan larik:

```sh
./build/unicorn26 check contoh/fungsi-larik.un
./build/unicorn26 run contoh/fungsi-larik.un
```

Output yang diharapkan:

```text
15
22
42
```

### 5. Bangun artefak `.uobj`

```sh
./build/unicorn26 build contoh/halo.un -o build/halo.uobj
./build/unicorn26 run build/halo.uobj
```

Perintah `build` menghasilkan IR portabel. Perintah `run` dapat menerima berkas `.un` maupun `.uobj`.

---

## Memasang di Android dan Termux

VieUnicorn menyediakan binary bootstrap Android ARM64 pada `dist/unicorn26-android-arm64`. Binary ini ditujukan untuk lingkungan Android ARM64 dan menggunakan Android linker. Validasi pada perangkat Android tertentu tetap perlu dilakukan setelah binary dipasang.

### Opsi A — gunakan binary yang disertakan

Dari direktori repositori di Termux:

```sh
chmod +x dist/unicorn26-android-arm64
./dist/unicorn26-android-arm64 version
./dist/unicorn26-android-arm64 targets
./dist/unicorn26-android-arm64 run contoh/halo.un
```

Jika Termux melaporkan masalah linker atau arsitektur, jangan mencoba menjalankan binary Linux ARM64 sebagai pengganti binary Android. Binary Android dan Linux menggunakan ABI/runtime sistem yang berbeda.

### Opsi B — bangun langsung di Termux

Pasang tool yang diperlukan:

```sh
pkg update
pkg install git golang make clang
```

Ambil repositori dan bangun:

```sh
git clone https://github.com/USERNAME/REPOSITORY.git
cd REPOSITORY
make build
./build/unicorn26 version
./build/unicorn26 run contoh/halo.un
```

Paket `make` tidak wajib. Jika belum tersedia atau ingin membangun secara langsung:

```sh
go build -trimpath -o build/unicorn26 ./cmd/unicorn26
```

### Arsitektur Android

Binary `dist/unicorn26-android-arm64` adalah binary Android ARM64. Binary tersebut bukan APK dan bukan aplikasi Android dengan antarmuka grafis. Ia merupakan executable command-line untuk dijalankan dari lingkungan yang mendukung Android linker, misalnya Termux.

---

## Menulis program VieUnicorn

Acuan bahasa yang lengkap berada di [`docs/SINTAKS.md`](docs/SINTAKS.md). Bagian berikut adalah pengantar yang dapat langsung dicoba.

### Kerangka program

```un
program "Nama Program"
    # pernyataan ditulis satu per baris
    cetak "Program dimulai"
selesai
akhir
```

Gaya A menggunakan newline sebagai pemisah pernyataan. Kepala blok tidak memakai titik dua dan pernyataan tidak perlu diakhiri titik koma.

### Komentar dan impor

```un
# komentar satu baris
#masukan <standar.layar>
#masukan "modul/pendukung.un"
```

`#masukan <nama.modul>` merujuk modul katalog pustaka. `#masukan "jalur/berkas.un"` memuat source file lokal. Jalur file relatif dihitung dari direktori berkas yang memuat arahan tersebut. Arahan `#arahan_sekali` dapat digunakan untuk mencegah pemuatan berulang pada file terkait.

Ingat: modul yang baru tercatat dalam manifest belum tentu sudah tersedia di runtime. Periksa statusnya di `pustaka/manifest.json` dan `docs/PUSTAKA.md`.

### Variabel, perubahan nilai, dan konstanta

```un
program "Variabel"
    buat nama = "VieUnicorn"
    buat umur = 26
    ubah umur = umur + 1
    tetap BATAS = 100

    cetak nama
    cetak umur
    cetak BATAS
selesai
```

- `buat` mendeklarasikan variabel.
- `ubah` mengubah nilai variabel atau elemen larik yang sudah ada.
- `tetap` mendeklarasikan konstanta.
- `bersama` mendeklarasikan nilai yang dimaksudkan untuk dibagikan lintas utas; akses tulis bersama membutuhkan sinkronisasi yang sesuai.

### Tipe data

Tipe ditulis sebelum nama variabel atau parameter pada deklarasi bertipe. Tipe yang terlihat pada kontrak bahasa saat ini antara lain `teks`, `desimal`, dan `desimal[]`.

```un
program "Tipe Data"
    teks nama = "VieUnicorn"
    desimal radius = 2.5
    desimal luas = 3.14 * radius * radius

    cetak nama
    cetak luas
selesai
```

Jangan mengasumsikan semua konversi implisit tersedia. Perilaku tipe dan konversi harus mengikuti kontrak serta implementasi runtime yang sedang digunakan.

### Operator dan perbandingan

Operator aritmetika utama adalah `+`, `-`, `*`, dan `/`. Operator bit ditulis dengan kata seperti `bitdan`, `bitatau`, `bitxor`, `geserkiri`, dan `geserkanan`.

Bentuk perbandingan menggunakan frasa:

- `lebih dari`;
- `kurang dari`;
- `sama dengan`;
- `bukan` untuk ketidaksamaan.

Kondisi dapat digabung dengan `dan` dan `atau`. `dan` mempunyai prioritas lebih tinggi daripada `atau`; gunakan tanda kurung ketika ingin membuat urutan ekspresi lebih eksplisit.

### Percabangan

```un
program "Percabangan"
    buat skor = 82

    jika skor lebih dari 90
        cetak "A"
    lainnya jika skor lebih dari 75
        cetak "B"
    lainnya
        cetak "Perlu latihan"
    tutup jika
selesai
```

### Perulangan

Perulangan berbasis kondisi:

```un
program "Perulangan"
    buat angka = 0
    selama angka kurang dari 5
        cetak angka
        ubah angka = angka + 1
    tutup selama
selesai
```

Perulangan berbasis rentang:

```un
program "Rentang"
    ulang nomor dari 1 sampai 5
        cetak nomor
    tutup
selesai
```

Batas rentang awal dan akhir dihitung sekali, dan nilai akhir ikut dijalankan sesuai kontrak sintaks. `berhenti` keluar dari perulangan terdalam, sedangkan `lanjut` menuju iterasi berikutnya. Dukungan detail pada backend/VM seed tidak selalu sama dengan dukungan pada runtime produksi; periksa dokumentasi status komponen.

### Fungsi

```un
program "Fungsi"
    fungsi tambah(a, b)
        kembalikan a + b
    tutup fungsi

    buat hasil = tambah(20, 22)
    cetak hasil
selesai
```

Fungsi dapat menerima hingga delapan parameter pada kontrak saat ini. Fungsi bertipe dapat mendeklarasikan tipe hasil dan parameter. Deklarasi awal fungsi dapat menggunakan `bakal`, dengan jumlah dan tipe parameter yang harus sesuai definisi.

### Larik

```un
program "Larik"
    buat angka = larik(3)
    ubah angka[0] = 10
    ubah angka[1] = 20
    ubah angka[2] = 30

    cetak angka[1]
selesai
```

`larik(n)` membuat larik sejumlah `n` elemen. `larik_desimal(n)` tersedia untuk larik desimal pada cakupan runtime tertentu. Akses indeks diperiksa ketika program berjalan. Batas, tipe elemen, dan dukungan backend harus diperiksa sebelum mengandalkan perilaku lintas runtime.

### Desimal

```un
program "Desimal"
    desimal jari = 2.5
    desimal luas = 3.14 * jari * jari
    cetak luas
    cetak jadi_bulat(luas)
selesai
```

Fungsi konversi dasar yang tercatat meliputi `jadi_desimal` dan `jadi_bulat`. Fungsi matematika lebih lanjut berada dalam modul pustaka terkait dan hanya dapat digunakan ketika implementasi modulnya tersedia.

### Penanganan kegagalan eksplisit

```un
program "Pemulihan"
    coba
        gagal 5
    kalau_gagal kode
        cetak kode
    tutup
selesai
```

Konstruksi `coba`/`kalau_gagal` menangani kegagalan eksplisit melalui `gagal`. Jangan menganggap semua kesalahan runtime—misalnya setiap jenis kesalahan indeks atau I/O—otomatis dapat ditangkap oleh mekanisme tersebut.

### Perhatikan sintaks yang mirip

`cetak nilai` adalah bentuk pernyataan keluaran. `cetak(nilai)` adalah bentuk pemanggilan fungsi bernama `cetak`. Untuk fungsi pustaka, gunakan namespace modul sesuai kontrak, contohnya `standar.layar cetak("Halo")`.

Untuk daftar keyword, grammar, contoh lengkap, batas tipe, dan perilaku ekspresi, gunakan [`docs/SINTAKS.md`](docs/SINTAKS.md), bukan hanya contoh ringkas README ini.

---

## Perintah compiler

Binary CLI utama adalah `unicorn26`. Setelah compiler dibangun menggunakan `make build`, jalankan `./build/unicorn26`. Daftar perintah juga dapat dilihat melalui `help`.

| Perintah | Fungsi |
|---|---|
| `version` | Menampilkan versi compiler serta OS/arsitektur host |
| `targets` | Menampilkan matriks target host compiler/VM bootstrap dan status toolchain |
| `modules` | Menampilkan modul dengan implementasi runtime parsial |
| `check file.un` | Memuat, mem-lex, mem-parse, dan memeriksa semantik source |
| `build file.un` | Membuat artefak IR `.uobj` |
| `run file.un` | Mengompilasi source ke memori lalu menjalankannya melalui runtime |
| `run file.uobj` | Membaca artefak `.uobj` lalu menjalankannya melalui runtime |
| `dump-ir file.un` | Menampilkan representasi AST dalam JSON |
| `dump-ir file.uobj` | Membaca `.uobj` lalu menampilkan representasi AST dalam JSON |
| `build-native file.un` | Menghasilkan executable ELF native untuk subset yang didukung |
| `help` | Menampilkan bantuan CLI |

### Memeriksa source

```sh
./build/unicorn26 check contoh/halo.un
```

Jika source diterima oleh frontend produksi, compiler menampilkan `OK` beserta jalur file. Bila ada kesalahan, compiler menampilkan diagnostik dan mengembalikan kode keluar nonzero.

### Membangun `.uobj`

```sh
./build/unicorn26 build contoh/halo.un -o build/halo.uobj
```

Opsi yang tersedia:

- `-o hasil.uobj` menentukan jalur keluaran;
- `--target portable-ir` menentukan metadata target artefak; `portable-ir` merupakan nilai baku.

ID target lain dapat diberikan untuk metadata target, tetapi tidak mengubah IR menjadi instruksi mesin. Daftar ID target dapat dilihat dengan `unicorn26 targets`.

### Menjalankan program

```sh
./build/unicorn26 run contoh/halo.un
./build/unicorn26 run build/halo.uobj
```

Untuk source `.un`, CLI menjalankan loader, frontend, semantic analyzer, lalu runtime. Untuk `.uobj`, CLI membaca artefak dan menjalankan representasi program yang tersimpan di dalamnya.

### Melihat representasi IR

```sh
./build/unicorn26 dump-ir contoh/halo.un
```

Perintah tersebut berguna untuk memeriksa struktur AST yang dibentuk frontend produksi. Output berupa JSON untuk pemeriksaan teknis, bukan format source yang ditujukan untuk diedit secara manual.

### Membangun executable native

```sh
./build/unicorn26 build-native contoh/native-halo.un \
  --target linux-x86_64 -o build/native-halo
./build/native-halo
```

Backend native yang disertakan hanya menerima subset pernyataan `cetak` dengan teks literal dan tanpa impor. Target yang tersedia adalah `linux-x86_64` dan `linux-arm64`. Backend ini menghasilkan ELF Linux mandiri untuk subset tersebut; bukan backend native penuh untuk seluruh sintaks bahasa.

---

## Format berkas dan jalur eksekusi

Perbedaan format berikut sangat penting agar artefak dari jalur yang berbeda tidak tertukar.

| Ekstensi/format | Digunakan oleh | Isi dan tujuan | Status kompatibilitas |
|---|---|---|---|
| `.un` | Compiler bootstrap dan seed | Source code VieUnicorn | Format source utama |
| `.uobj` | Compiler/runtime produksi Go | `UNICORN26-IR` versi 0.1.0, JSON berversi yang menyimpan metadata dan AST | Dapat dibaca oleh runtime Go yang sesuai |
| `.uir` | Seed IR Writer/Reader | `UNICORN26-SEED-IR` 0.1.0 dengan bentuk `flat-ast-v1` | Bukan `.uobj`; tidak dijalankan oleh VM produksi |
| VIR-0 | Pipeline seed | Virtual Instruction Stream hasil lowering AST | Bentuk antara; diverifikasi oleh seed verifier |
| CFG-0 | Pipeline seed | Control-flow graph berbasis basic block dan edge | Bentuk antara sebelum CFIR |
| CFIR-0/CFIR-1 | Pipeline seed/native runner | Instruksi dan metadata fungsi hasil pipeline seed | Hanya subset yang didukung runner dapat dieksekusi |
| `.ucfir` | Native CFIR Runner | Artefak JSON CFIR yang dibaca runner C11 | Bukan `.uobj` atau source `.un` |
| ELF native | Backend `build-native` atau build Native CFIR Runner | Executable Linux untuk arsitektur tertentu | Dukungan berbeda sesuai executable dan backend |
| `.wasm` | Binary compiler bootstrap hasil build silang | WebAssembly executable bagi host/runtime yang sesuai | Bukan output native dari semua program VieUnicorn |

### `.uobj` produksi

Format produksi diberi identitas `UNICORN26-IR` dengan versi `0.1.0`. Artefak memuat format, versi, nama program, metadata target, SHA-256 source, daftar impor, dan program AST. Penulisan artefak dilakukan melalui file sementara sebelum dipindah ke nama tujuan.

### `.uir` seed

Seed IR memiliki writer dan reader yang ditulis dalam VieUnicorn. Pipeline ini mengembangkan serialisasi AST datar, rekonstruksi graph, transformasi overlay, verifikasi struktur, fingerprint, lowering VIR-0, CFG-0, CFIR-0/1, dan VM seed. Format tersebut adalah jalur eksperimen/bootstrap internal dan tidak boleh dianggap identik dengan `.uobj` produksi.

### CFIR dan Native CFIR Runner

Native CFIR Runner membaca artefak CFIR 1.2.0 dan Host ABI 3.0. Source runner berada di `native/cfir/` dan adapter Host ABI berada di `native/hostabi/`. Runner ini berjalan sebagai program C11 mandiri tanpa menghubungkan Go, tetapi hanya mendukung subset opcode, built-in, tipe nilai, serta batas sumber daya yang didokumentasikan.

---

## Arsitektur internal

Gambaran sederhana alur compiler bootstrap:

```text
source .un
   │
   ▼
loader
   ├── membaca source utama
   ├── menyelesaikan #masukan file lokal
   └── memvalidasi modul pustaka yang dikenal
   │
   ▼
lexer
   ├── token
   └── lokasi file/baris/kolom
   │
   ▼
parser
   ├── struktur pernyataan
   ├── ekspresi
   └── AST
   │
   ▼
semantic analyzer
   ├── resolusi nama
   ├── pemeriksaan tipe yang tersedia
   └── validasi konteks pernyataan
   │
   ├───────────────┐
   ▼               ▼
 .uobj          runtime
   │               │
   ▼               ▼
 portable IR    output/efek program
```

Diagram tersebut menjelaskan jalur Go bootstrap produksi. Jalur seed VieUnicorn dan jalur Native CFIR Runner mempunyai format serta tahapan yang berbeda. Detail komponen dirinci pada [`docs/ARSITEKTUR.md`](docs/ARSITEKTUR.md).

### Komponen frontend

`internal/frontend/` memuat token, lexer, AST, parser, dan semantic analyzer Go. Lexer mengenali identifier Unicode, komentar, literal numerik, string dengan escape, operator, dan lokasi sumber. Parser membentuk struktur program dan AST ekspresi. Semantic analyzer memeriksa aturan nama, deklarasi, fungsi, assignment, serta batasan tipe yang sudah diimplementasikan.

### Loader

`internal/loader/` menangani arahan `#masukan`. Impor file lokal diproses relatif terhadap file yang memuatnya dan pemuatan berulang dilacak. Impor modul pustaka diperiksa melalui registry; nama modul yang belum tersedia harus ditolak, bukan dibuatkan implementasi palsu.

### Format IR dan runtime

`internal/ir/` menulis dan membaca `.uobj`. `internal/runtime/` menjalankan AST, mengelola lingkungan variabel, fungsi, ekspresi, kontrol alur, built-in, serta operasi runtime lain yang sudah tersedia. Runtime ini adalah jalur produksi bootstrap Go, bukan seed VM di `bibit/ir_vm.un`.

### Backend native ELF

`internal/native/` membentuk executable ELF64 Linux x86-64 atau ARM64 tanpa mengandalkan linker eksternal untuk subset awal. Backend menulis struktur ELF dan instruksi untuk syscall Linux `write` serta `exit`. Ia menolak bentuk program yang belum didukung.

### Target host

`internal/targets/` menyimpan pemetaan OS/arsitektur untuk compiler bootstrap dan VM. Registry target menunjukkan status toolchain, bukan matriks kompatibilitas seluruh fitur bahasa. Perintah `targets` adalah tempat melihat status terbaru yang tersimpan dalam source repository ini.

---

## Seed compiler yang ditulis dalam VieUnicorn

Direktori `bibit/` memuat komponen compiler yang mulai diimplementasikan menggunakan bahasa VieUnicorn. Seed dipanggil melalui `bibit/sumber.un` dan masih dijalankan oleh VM bootstrap Go.

### Frontend seed

| Berkas | Peran |
|---|---|
| `bibit/lexer.un` | Lexer awal yang ditulis dalam VieUnicorn |
| `bibit/parser.un` | Parser struktur dan Pratt untuk ekspresi |
| `bibit/semantic.un` | Semantic analyzer seed |
| `bibit/sumber.un` | Program seed yang memuat dan menjalankan komponen seed |

Parser seed menggunakan kontrak AST pernyataan tujuh slot dan AST ekspresi enam slot. Perkembangannya mencakup node cabang `lainnya`/`lainnya jika`, rentang perulangan, binding `kalau_gagal`, serta ekspresi properti objek. Lexer seed menyimpan lokasi token, sedangkan diagnostik parser dan sebagian semantic analyzer menampilkan informasi sumber berbasis byte. Meskipun sudah lebih luas daripada parser struktur awal, implementasinya masih parsial dan bukan frontend produksi.

### Pipeline IR seed

| Berkas | Peran |
|---|---|
| `ir_writer.un` | Menulis format `UNICORN26-SEED-IR` |
| `ir_reader.un` | Membaca kembali format seed IR |
| `ir_graph.un` | Merekonstruksi relasi graph statement dan ekspresi |
| `ir_transform.un` | Membentuk overlay transformasi non-destruktif dan constant folding terbatas |
| `ir_verify.un` | Memverifikasi bentuk node dan fingerprint struktural kanonis |
| `ir_lower.un` | Menurunkan AST ke Virtual Instruction Stream VIR-0 |
| `ir_vir_verify.un` | Memverifikasi opcode, referensi AST, token, rentang statement, dan metadata stack |
| `ir_cfg.un` | Membentuk Control Flow Graph CFG-0 |
| `ir_jump.un` | Menurunkan CFG menjadi CFIR-0 dan menyelesaikan target jump |
| `ir_vm.un` | Menjalankan subset CFIR-0/1 |
| `ir_value.un` | Mengelola nilai runtime bertag pada VM seed |
| `ir_function.un` | Menangani descriptor fungsi dan call-frame pada CFIR-1 |
| `ir_array.un` | Menambahkan dukungan larik pada jalur seed |
| `ir_object.un` | Menambahkan nilai objek pada jalur seed |
| `ir_host.un` | Mendefinisikan operasi Host ABI pada jalur seed |
| `ir_source_loader.un` | Komponen pemuatan source pada pipeline seed |
| `ir_source_function.un` | Lowering fungsi source-level ke bentuk seed |

### Transformasi dan verifikasi

Seed IR Writer/Reader menggunakan struktur JSON yang memungkinkan AST diserialisasi dan dibaca kembali. Graph reconstruction menghubungkan relasi parent/child dan daftar ekspresi. Transformasi awal berfokus pada constant folding literal yang aman, sementara verifier memeriksa struktur dan fingerprint tanpa memutasi AST asal.

Tahap berikutnya membentuk VIR-0 berbasis stack. Setiap instruksi membawa informasi opcode, operand/immediate, referensi node sumber, token sumber, dan metadata stack. Verifier VIR-0 memeriksa konsistensi instruksi secara terpisah. CFG-0 memetakan control flow ke basic block dan edge; CFIR-0 kemudian mengubah edge menjadi terminator jump serta relocation. CFIR-1 memperluas model dengan body fungsi dan call-frame.

### Model nilai dan fitur seed

VM seed mengembangkan nilai bertag seperti `KOSONG`, `ANGKA`, `TEKS`, dan `BOOLEAN`, lalu menambahkan dukungan objek dan larik untuk subset instruksi yang telah dibuat. Batas yang tercatat mencakup arena nilai per eksekusi, jumlah handle, kedalaman call-frame, dan dukungan opcode.

Fitur seperti `CALL_VALUE`/closure, assignment properti, garbage collection, sebagian bentuk iterasi, exception umum, serta kesetaraan penuh dengan runtime produksi belum dapat dianggap selesai hanya dari keberadaan source seed. Rincian tiap tahap disimpan pada dokumen `SEED-IR-*`.

---

## Native CFIR Runner dan Host ABI

Repositori juga memuat jalur runtime native yang ditulis dalam C11. Jalur ini terpisah dari compiler Go bootstrap dan seed VM.

### Native CFIR Runner v5

`native/cfir/runner.c` bersama `native/cfir/json.c` mengimplementasikan runner mandiri untuk format `UNICORN26-SEED-CFIR` 1.2.0. Runner tidak menautkan atau menjalankan Go. Versi v5 memperluas runtime integer/array/object/function yang telah ada dengan dukungan decimal binary64, nilai bertag `DESIMAL`, promosi aritmetika integer/desimal, deklarasi bertipe `teks`/`desimal`, dan `array.new_decimal`.

Subset yang dijelaskan source runner meliputi:

- nilai bertag kosong, integer signed 64-bit, decimal binary64 finite, teks UTF-8, boolean, referensi objek, dan referensi larik;
- operasi aritmetika dan perbandingan yang tersedia bagi tipe tersebut;
- larik, akses indeks, mutasi indeks, dan constructor larik yang didukung;
- objek, pembacaan properti, serta operator pembanding objek yang ada;
- pemanggilan fungsi bernama, nested call, rekursi, dan batas 128 call-frame;
- jump, branch, print, Host ABI call, serta capability enforcement.

Batas sumber daya termasuk maksimum 2.048 larik, 65.536 elemen larik total, maksimum 8.192 elemen per larik, 2.048 objek, 32 properti per objek, kedalaman builder objek 64, dan maksimum 128 call-frame. Batas ini harus dianggap sebagai kontrak runner versi yang disertakan, bukan batas universal seluruh bahasa.

Objek bersifat reference-based. Assignment properti belum tersedia karena seed IR belum menghasilkan opcode property-set. Perbandingan objek mengikuti semantik versi B25 dan tidak otomatis melakukan deep comparison rekursif untuk semua nested reference. Pembagian integer/integer mengikuti perilaku integer dari versi runtime sebelumnya.

### Native Host ABI v3

`native/hostabi/` berisi adapter C untuk operasi host-effectful. Kontrak saat ini menyebut Host ABI `3.0` dan result contract `HostCallResult-1`.

Operasi yang didokumentasikan mencakup:

- console I/O: `io.print_line`, `io.write`, `io.newline`, `io.read_text`;
- filesystem: `fs.read_text`, `fs.write_text`, `fs.append_text`, `fs.file_size`, `fs.remove_file`, `fs.absolute_path`;
- process arguments: `process.arg_count`, `process.arg_at`;
- clock: `time.unix_seconds`.

Adapter memeriksa capability mask sebelum operasi dijalankan. Teks hasil dibatasi ukuran kapasitas Host ABI. Pemanggil bertanggung jawab menyediakan konteks proses dan capability mask yang sesuai. Adapter ini belum menerapkan sandbox/root confinement filesystem.

### Membangun runner C11

```sh
make build-native-runner
```

Atau gunakan perintah compiler C langsung:

```sh
cc -std=c11 -O2 -Wall -Wextra -Werror -pedantic \
  -D_POSIX_C_SOURCE=200809L \
  -Inative/hostabi -Inative/cfir \
  native/cfir/runner.c native/cfir/json.c native/hostabi/hostabi.c \
  -lm -o build/vu-cfir-runner
```

Runner dijalankan dengan artefak `.ucfir` yang sesuai kontrak formatnya:

```sh
./build/vu-cfir-runner program.ucfir
```

Opsi capability dan argumen program:

```sh
./build/vu-cfir-runner program.ucfir --cap 45 -- /path/from/program
```

Jangan berikan source `.un` atau `.uobj` kepada runner ini dengan asumsi runner akan bertindak sebagai compiler. Runner hanya menerima artefak CFIR yang kompatibel.

### Binary runner di `dist/`

`dist/vu-cfir-runner` merupakan binary Android ARM64 pada arsip ini, bukan binary Linux x86-64 universal. Untuk host lain, bangun dari source dengan compiler C11 yang tersedia pada platform tersebut.

---

## Pustaka VieUnicorn

Katalog pustaka disimpan pada `pustaka/` dan `pustaka/manifest.json`. Manifest snapshot ini memuat **441 modul** dengan pembagian namespace berikut:

| Namespace | Jumlah entri |
|---|---:|
| `standar` | 226 |
| `linux` | 132 |
| `platform` | 83 |
| **Total** | **441** |

Status implementasi dari manifest:

| Status | Jumlah | Arti |
|---|---:|---|
| `runtime-partial` | 22 | Sebagian API modul memiliki implementasi runtime; cakupan tidak boleh diasumsikan lengkap |
| `catalogued-pending` | 419 | Nama, deskripsi, dan metadata API tercatat, tetapi modul belum dipindahkan menjadi implementasi runtime penuh |

Perintah:

```sh
./build/unicorn26 modules
```

menampilkan modul yang memiliki implementasi runtime parsial. Untuk melihat data per modul, baca `pustaka/manifest.json` dan [`docs/PUSTAKA.md`](docs/PUSTAKA.md).

### Kelompok pustaka

- **`standar`** berisi rancangan modul umum seperti teks, matematika, algoritma, data, struktur, sistem, jaringan, waktu, dan utilitas.
- **`linux`** berisi rancangan API yang dekat dengan fasilitas sistem operasi Linux seperti proses, memori, perangkat, jaringan, file, dan syscall.
- **`platform`** berisi metadata API platform dan layanan yang ditujukan untuk pengembangan lintas sistem.

Nama namespace atau deskripsi pada manifest bukan bukti bahwa seluruh API siap dipanggil. Periksa status modul dan runtime yang digunakan.

---

## Dukungan platform

Ada dua hal berbeda yang sering disebut “dukungan platform” dalam proyek ini:

1. **Host compiler/VM bootstrap:** binary Go compiler dan runtime yang dibangun untuk sistem operasi dan arsitektur CPU tertentu.
2. **Backend native program:** kemampuan mengubah source program VieUnicorn langsung menjadi executable native untuk arsitektur tertentu.

Dukungan pertama lebih luas daripada dukungan kedua. `.uobj` adalah IR portabel yang membutuhkan runtime VieUnicorn pada target. Backend native program saat ini hanya menghasilkan ELF Linux x86-64/ARM64 untuk subset pernyataan `cetak` teks literal tanpa impor.

### Inventaris binary dalam snapshot ini

Folder `dist/` sengaja memisahkan binary yang selaras dengan source saat ini dari artefak historis. Ini penting karena arsip sumber awal memuat beberapa generasi compiler yang berbeda.

| Lokasi | Target | Status |
|---|---|---|
| `dist/unicorn26-android-arm64` | Android ARM64 | Compiler bootstrap B27, selaras dengan source; cross-build dan masih perlu validasi langsung di perangkat Android/Termux |
| `dist/vu-cfir-runner` | Android ARM64 | Native CFIR Runner C11; executable native terpisah dari compiler Go |
| `dist/native-examples/` | Linux x86-64 dan ARM64 | Contoh ELF native minimal dari backend awal, bukan compiler umum |
| `dist/legacy/bootstrap-25/` | Linux x86-64 dan ARM64 | Compiler B25 historis, tidak selaras dengan source B27 |
| `dist/legacy/bootstrap-4/` | Beberapa target Linux, Windows, macOS, FreeBSD, dan WebAssembly | Compiler B4 historis, tidak selaras dengan source B27 |

**Binary bootstrap aktif lintas platform selain Android ARM64 tidak disertakan dalam snapshot ini.** Daftar target yang didukung toolchain Go bukan daftar binary rilis yang tersedia. Untuk host lain, bangun compiler dari source menggunakan Go toolchain yang sesuai atau lakukan cross-build manual. Hasil cross-build tetap perlu dijalankan dan divalidasi pada OS/arsitektur tujuan.

Jangan memindahkan binary dari `dist/legacy/` ke jalur rilis utama tanpa memverifikasi kompatibilitas versi dan source. Detail inventaris serta checksum ada di [`dist/README.md`](dist/README.md).

### Target yang belum tersedia sebagai binary rilis

Registry juga mencatat target yang membutuhkan toolchain khusus atau belum disertakan pada folder `dist/`, termasuk sebagian target Android non-ARM64, BSD tertentu, Windows 32-bit/ARM 32-bit, dan MIPS64 little-endian. Status `go-toolchain-listed` berarti target tersebut terdaftar pada toolchain Go, bukan bahwa binary proyek sudah dibangun atau diuji.

### Cross-build manual

Contoh membangun Linux ARM64 dari host Go:

```sh
GOOS=linux GOARCH=arm64 CGO_ENABLED=0 \
  go build -trimpath -o dist/unicorn26-linux-arm64 ./cmd/unicorn26
```

Contoh Windows x86-64:

```sh
GOOS=windows GOARCH=amd64 CGO_ENABLED=0 \
  go build -trimpath -o dist/unicorn26-windows-amd64.exe ./cmd/unicorn26
```

Build Android umumnya membutuhkan konfigurasi Android NDK dan linker Android yang sesuai. Jangan menganggap perintah cross-build Linux biasa menghasilkan binary Android yang valid.

Untuk matriks target, status, dan batasan lebih lanjut, baca [`docs/PLATFORM.md`](docs/PLATFORM.md).

### Verifikasi checksum binary

Dari root repositori, checksum artefak aktif dan contoh native diperiksa dengan:

```sh
(cd dist && sha256sum -c SHA256SUMS)
```

Arsip compiler historis mempunyai manifest masing-masing:

```sh
(cd dist/legacy/bootstrap-25 && sha256sum -c SHA256SUMS)
(cd dist/legacy/bootstrap-4 && sha256sum -c SHA256SUMS)
```

Checksum hanya menjamin kecocokan byte terhadap manifest yang disediakan. Ia bukan audit keamanan supply-chain ataupun bukti bahwa binary telah berhasil dijalankan pada seluruh perangkat sasaran.

---

## Struktur repositori

Struktur utama proyek:

```text
.
├── README.md
├── LICENSE
├── .github/
│   └── workflows/ci.yml  # CI build dan pengujian GitHub Actions
├── CONTRIBUTING.md
├── Makefile
├── go.mod
├── .gitignore
├── .gitattributes
│
├── bibit/                 # compiler seed yang ditulis dalam VieUnicorn
├── cmd/
│   └── unicorn26/         # entry point CLI Go
├── internal/
│   ├── frontend/          # lexer, token, AST, parser, semantic analyzer
│   ├── ir/                # artefak IR produksi .uobj
│   ├── loader/            # loader source dan #masukan
│   ├── native/            # backend ELF Linux tahap awal
│   ├── runtime/           # runtime produksi Go
│   ├── stdlib/            # registry dan metadata pustaka
│   └── targets/           # matriks OS/CPU compiler bootstrap
│
├── native/
│   ├── cfir/              # Native CFIR Runner C11
│   ├── hostabi/           # adapter Native Host ABI v3
│   └── tests/             # test native Host ABI
│
├── pustaka/
│   ├── standar/           # metadata/source modul namespace standar
│   ├── linux/             # modul namespace Linux
│   ├── platform/          # modul namespace platform
│   └── manifest.json     # katalog 441 modul
│
├── docs/                  # spesifikasi dan dokumentasi teknis
├── contoh/                # program demonstrasi untuk pengguna
├── testdata/              # fixture/regression source
├── tools/                 # utilitas dan simulasi terminal
├── dist/                  # binary aktif, contoh native, dan checksum
│   ├── native-examples/   # executable ELF demo
│   └── legacy/            # binary bootstrap historis B25 dan B4
└── build/                 # hasil build lokal; diabaikan Git
```

### Perbedaan `contoh/` dan `testdata/`

`contoh/` berisi program yang ditujukan untuk dibaca, dipelajari, dan dijalankan pengguna. `testdata/` berisi fixture source yang digunakan selama pengembangan dan regresi, termasuk fixture untuk milestone B28. Keberadaan file fixture tidak berarti seluruhnya otomatis dijalankan oleh `go test ./...`.

### Catatan mengenai `tools/`

`tools/unicorn.sh` adalah utilitas simulasi kompilasi terminal yang memiliki dokumentasi tersendiri di `tools/PANDUAN.md`. Bagian temuan diagnostik pada simulasi tersebut diacak dan tidak menghasilkan artefak compiler produksi. Gunakan binary `unicorn26` untuk memeriksa, membangun, dan menjalankan program melalui compiler bootstrap sebenarnya.

---

## Membangun dari source

### Compiler bootstrap Go

Bangun binary lokal:

```sh
mkdir -p build
go build -trimpath -o build/unicorn26 ./cmd/unicorn26
```

Atau:

```sh
make build
```

Jalankan:

```sh
./build/unicorn26 help
```

### Membangun Native CFIR Runner

Pastikan `cc` menunjuk compiler C11:

```sh
cc --version
make build-native-runner
```

Output runner berada di `build/vu-cfir-runner`. Binary tersebut dibuat untuk host saat ini.

### Membersihkan hasil build

```sh
make clean
```

Perintah tersebut hanya menghapus direktori `build/`. Binary rilis yang disimpan di `dist/` tidak dihapus.

---

## Pengujian dan verifikasi

Target pengujian tersedia melalui Makefile. GitHub Actions menjalankan build, tes Go/native, analisis statis, contoh bahasa, dan build Native CFIR Runner pada setiap push dan pull request melalui `.github/workflows/ci.yml`.

### Seluruh tes bawaan

```sh
make test
```

Perintah itu menjalankan dua kelompok tes:

1. `go test ./...` untuk paket Go;
2. kompilasi dan eksekusi `native/tests/test_hostabi.c` bersama `native/hostabi/hostabi.c`.

Tes native Host ABI menggunakan direktori sementara absolut agar pemeriksaan `fs.absolute_path` tidak bergantung pada apakah `TMPDIR` bernilai relatif atau absolut.

### Tes Go saja

```sh
make test-go
```

atau:

```sh
go test ./...
```

### Tes Native Host ABI saja

```sh
make test-native-hostabi
```

Tes tersebut memasok satu baris input untuk menguji `io.read_text` dan memeriksa operasi I/O, filesystem, argumen proses, clock, tipe argumen, capability, serta penanganan operasi tidak dikenal.

### Pemeriksaan tambahan

```sh
make vet
go vet ./...
```

### Menjalankan contoh

```sh
make examples
```

Target tersebut memeriksa dan menjalankan contoh dasar, fungsi/larik, serta kendali alur.

### Cara membaca hasil pengujian

- **Build berhasil:** source dapat dikompilasi menjadi binary.
- **Unit test lulus:** test yang tercakup pada paket tersebut sesuai ekspektasi.
- **Smoke test berhasil:** jalur penggunaan tertentu telah dicoba.
- **Cross-build berhasil:** compiler Go mampu menghasilkan binary untuk target yang dipilih.
- **Validasi perangkat:** binary benar-benar dijalankan pada OS dan arsitektur yang dimaksud.
- **Self-hosting:** compiler VieUnicorn dapat membangun compiler VieUnicorn dan melewati pemeriksaan bootstrap berulang.

Satu status tidak menggantikan status yang lain. Repositori ini tidak mengklaim self-hosting atau validasi fisik seluruh target hanya karena beberapa build dan tes berhasil.

---

## Dokumentasi teknis

Dokumen berikut menjelaskan bagian proyek secara lebih mendalam.

| Dokumen | Isi |
|---|---|
| [`docs/SINTAKS.md`](docs/SINTAKS.md) | Kontrak sintaks Gaya A, pernyataan, ekspresi, tipe, fungsi, koleksi, dan kontrol alur |
| [`docs/ARSITEKTUR.md`](docs/ARSITEKTUR.md) | Susunan komponen compiler, jalur runtime, target, dan batas backend native |
| [`docs/BOOTSTRAP.md`](docs/BOOTSTRAP.md) | Status implementasi bootstrap dan komponen yang belum selesai |
| [`docs/MIGRASI-GO.md`](docs/MIGRASI-GO.md) | Roadmap migrasi Go ke VieUnicorn dan gerbang self-hosting |
| [`docs/PLATFORM.md`](docs/PLATFORM.md) | Matriks platform, makna status target, cross-build, dan batas IR portabel |
| [`docs/PUSTAKA.md`](docs/PUSTAKA.md) | Katalog modul dan status implementasi pustaka |
| [`docs/RILIS.md`](docs/RILIS.md) | Riwayat milestone dan catatan rilis |
| [`docs/SEED-PARSER.md`](docs/SEED-PARSER.md) | Kontrak dan batas parser seed VieUnicorn |
| [`docs/STANDAR-PENULISAN.md`](docs/STANDAR-PENULISAN.md) | Gaya penulisan kode, penamaan, tipe, error, modul, dan keamanan |
| [`native/cfir/README.md`](native/cfir/README.md) | Build, penggunaan, subset, dan batas Native CFIR Runner v5 |
| [`native/hostabi/README.md`](native/hostabi/README.md) | Host ABI v3, capability, operasi, batas, build, dan pengujian adapter |
| [`tools/PANDUAN.md`](tools/PANDUAN.md) | Cara menggunakan utilitas simulasi kompilasi terminal |

Dokumen `docs/SEED-IR-*.md` membahas kontrak internal Writer, Reader, Graph, Transform, Verifier, Lowerer, CFG, CFIR, VM, nilai, fungsi, objek, dan larik. Dokumen tersebut adalah dokumentasi implementasi seed, bukan spesifikasi bahwa semua fitur telah tersedia pada compiler produksi.

---

## Riwayat bootstrap

Nomor bootstrap menandai tahap pengembangan. Versi CLI produksi pada snapshot ini tetap dapat diperiksa melalui `unicorn26 version`.

| Tahap | Fokus pengembangan |
|---|---|
| Bootstrap awal | Menetapkan kontrak sintaks, compiler Go baru, frontend, loader, `.uobj`, runtime, registry target, dan katalog pustaka |
| B4 | Memulai lexer tahap-1 yang ditulis dalam VieUnicorn |
| B5–B6 | Mengembangkan parser struktur dan Pratt parser untuk ekspresi |
| B7–B9 | Mengembangkan semantic analyzer seed, scope dasar, tipe, cabang, rentang, dan binding catch |
| B10–B13 | Memulai seed IR Writer/Reader dan rekonstruksi graph |
| B14 | Menambahkan transformasi overlay dan constant folding terbatas |
| B15 | Menambahkan IR verifier dan canonical structural fingerprint |
| B16 | Menambahkan lowering AST ke Virtual Instruction Stream VIR-0 |
| B17 | Menambahkan verifier independen untuk VIR-0 |
| B18 | Membentuk CFG-0 dengan basic block dan edge |
| B19 | Menurunkan CFG menjadi CFIR-0 dan menyelesaikan relocation jump |
| B20 | Menambahkan VM seed untuk subset CFIR-0 |
| B21 | Menambahkan tagged-value arena pada VM seed |
| B22 | Menambahkan descriptor fungsi, `CALL_NAME`, call-frame, nested call, dan rekursi pada CFIR-1 |
| B23 | Menghubungkan deklarasi fungsi source-level ke CFIR-1 untuk subset yang didukung |
| B24 | Memperkuat kontrak prototype, tipe parameter/hasil, dan return-path fungsi bertipe |
| B25 | Menambahkan tagged object runtime, builder objek, akses properti, dan pembanding objek |
| B26 | Menambahkan tagged array runtime, literal larik, constructor larik, dan `INDEX_GET` |
| B27 | Menambahkan mutasi elemen larik melalui assignment indeks dan `INDEX_SET` |
| B28 native | Mengembangkan Native CFIR Runner C11, decimal runtime, array decimal, dan Host ABI native; bukan bukti compiler telah self-hosting |

Milestone yang tercatat di atas tidak selalu identik dengan versi CLI produksi. Untuk rincian per tahap dan batas fitur, baca [`docs/RILIS.md`](docs/RILIS.md), [`docs/BOOTSTRAP.md`](docs/BOOTSTRAP.md), serta [`docs/MIGRASI-GO.md`](docs/MIGRASI-GO.md).

---

## Kontribusi

Kontribusi berupa perbaikan compiler, runtime, dokumentasi, contoh, pustaka, atau pengujian sangat dihargai. Sebelum mengubah perilaku bahasa, baca kontrak sintaks dan dokumentasi arsitektur agar perubahan tidak merusak kompatibilitas tanpa sengaja.

Pedoman kontribusi tersedia di [`CONTRIBUTING.md`](CONTRIBUTING.md). Secara umum, kontribusi sebaiknya:

1. menjelaskan masalah yang ingin diselesaikan;
2. memisahkan implementasi yang sudah selesai dari rencana lanjutan;
3. menyertakan contoh atau fixture untuk perubahan perilaku;
4. menjalankan tes yang relevan;
5. memperbarui dokumentasi saat kontrak atau batas implementasi berubah.

Jangan menandai API pustaka, fitur bahasa, dukungan platform, atau tahap self-hosting sebagai selesai tanpa implementasi dan verifikasi yang sesuai.

---

## Mengunggah repositori ke GitHub

Setelah folder proyek berada di perangkat yang akan digunakan untuk push, jalankan dari direktori akar repositori:

```sh
git init -b main
git add .
git status
git commit -m "Prepare VieUnicorn 26 repository"
git remote add origin https://github.com/USERNAME/REPOSITORY.git
git push -u origin main
```

Ganti `USERNAME` dan `REPOSITORY` dengan akun serta nama repositori GitHub yang benar. Buat repositori kosong di GitHub terlebih dahulu; jangan membuat README, LICENSE, atau `.gitignore` kedua di sisi GitHub karena file tersebut sudah disiapkan di folder proyek ini. Periksa hasil `git status` sebelum commit agar file yang tidak dimaksudkan ikut terunggah.

GitHub akan mengenali lisensi melalui file `LICENSE` di root. Pastikan file tersebut tetap bernama `LICENSE` dan jangan menggantinya dengan ringkasan lisensi.

---

## Lisensi

VieUnicorn 26 didistribusikan di bawah **GNU General Public License versi 3.0 saja** (`GPL-3.0-only`). Teks lengkap lisensi terdapat di berkas [`LICENSE`](LICENSE).

Secara umum, GPL-3.0 memberikan kebebasan untuk menjalankan, mempelajari, memodifikasi, dan mendistribusikan perangkat lunak sesuai syarat lisensi. Ketika mendistribusikan salinan atau karya turunan yang tercakup oleh GPL-3.0, kewajiban lisensi yang relevan—termasuk penyediaan source code yang sesuai dan penyertaan pemberitahuan lisensi—tetap berlaku.

Lisensi perangkat lunak ini tidak otomatis memberikan hak atas merek dagang, nama, logo, atau aset pihak ketiga yang mungkin memiliki ketentuan terpisah. Periksa hak atas setiap kontribusi atau aset sebelum mendistribusikannya.

**SPDX-License-Identifier:** `GPL-3.0-only`

---

## Pernyataan batasan dan garansi

VieUnicorn 26 masih dalam pengembangan aktif. Sebagian komponen merupakan bootstrap, sebagian merupakan seed eksperimental, dan sebagian merupakan runtime native dengan cakupan terbatas. Perilaku, kompatibilitas, format artefak, API, serta dukungan platform dapat berubah mengikuti milestone dan versi yang didokumentasikan.

Perangkat lunak ini disediakan **tanpa garansi**, sejauh diizinkan oleh hukum yang berlaku. Lihat bagian penyangkalan garansi dan pembatasan tanggung jawab di `LICENSE` untuk ketentuan lisensi yang lengkap.

---

<p align="center">
  <strong>VieUnicorn 26</strong><br>
  <em>Bahasa sendiri. Sintaks sendiri. Langkah demi langkah menuju compiler mandiri.</em>
</p>
