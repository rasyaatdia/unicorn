# Catatan rilis 26.0.0-bootstrap.1

> Catatan historis: entri rilis di bawah merekam keadaan pada saat milestone dibuat. Tidak semua script eksperimen atau otomasi yang pernah disebutkan dalam catatan lama disertakan pada snapshot repositori sekarang. Gunakan daftar aktual di `tools/` dan instruksi pada README untuk alur yang tersedia saat ini.

- Menetapkan `SINTAKS.md` dari spesifikasi VieUnicorn Gaya A sebagai kontrak publik.
- Menambahkan compiler bootstrap Go baru tanpa dependensi pihak ketiga.
- Menambahkan lexer, parser, AST, pemeriksaan semantik dasar, loader, format IR portabel, dan VM.
- Menyediakan target build compiler Linux x86-64, Linux ARM64, dan Android ARM64.
- Menulis ulang katalog metadata 441 modul tanpa menyalin source implementasi lama.
- Mengaktifkan subset runtime; pustaka yang belum diporting ditolak ketika dimuat.
- Tidak mengklaim self-hosting atau backend executable native.

## 26.0.0-bootstrap.2

- Memperluas registry target host compiler/VM menjadi Android, Linux multi-arsitektur, Windows, macOS, BSD, dan WebAssembly.
- Menambahkan `unicorn26 targets` dengan matriks platform/perangkat.
- Menambahkan validasi `--target` berdasarkan registry yang sama.
- Menambahkan otomasi cross-build binary bootstrap pada tahap pengembangan tersebut.
- Menambahkan `docs/PLATFORM.md` yang menjelaskan kelas perangkat dan batasan dukungan.
- Tetap menegaskan `.uobj` sebagai IR portabel; belum ada klaim backend native program Unicorn.


## 26.0.0-bootstrap.3

- Menambahkan backend native ELF64 mandiri untuk Linux x86-64 dan ARM64.
- Menambahkan perintah `build-native` yang eksplisit; tidak melakukan fallback diam-diam ke VM.
- Subset native pertama mendukung satu atau lebih `cetak` dengan teks literal dan menolak fitur lain secara jelas.
- ELF x86-64 berhasil dieksekusi pada host; ELF ARM64 dibangun dan diverifikasi dengan `readelf`, tetapi belum dijalankan pada perangkat ARM64 fisik/emulator.
- Memperketat batas jarak ADR pada backend ARM64.


## 26.0.0-bootstrap.4

- Memulai migrasi Go menuju self-hosting secara bertahap.
- Menambahkan `bibit/lexer.un`, lexer tahap-1 yang ditulis dalam VieUnicorn.
- Mengubah `bibit/sumber.un` menjadi seed yang memanggil lexer VieUnicorn.
- Memperluas rantai `lainnya jika` agar dapat berlanjut lebih dari satu kondisi.
- Memperbarui 16 target compiler/VM bootstrap dan binary Android ARM64 ke bootstrap.4.
- Menambahkan `docs/MIGRASI-GO.md` dengan tahapan dan gerbang penghapusan Go.
- Validasi eksternal: lexer UTF-8, angka, desimal, string escape, komentar, newline, operator, sentinel, dan string tak tertutup.

Batasan: lexer VieUnicorn masih tahap awal. Parser, semantik, IR, VM, dan backend belum dipindahkan dari Go. Proyek belum self-hosting. Pengujian tetap berada di luar direktori `unicorn26/`.


## 26.0.0-bootstrap.5

- Menambahkan `bibit/parser.un`, parser struktur tahap-2 yang ditulis dalam VieUnicorn.
- Seed `bibit/sumber.un` sekarang memuat lexer dan parser struktur Unicorn.
- Parser menghasilkan indeks AST linear dengan jenis pernyataan, rentang token, kedalaman, dan label; ekspresi belum dibentuk menjadi AST operator.
- Parser memvalidasi blok `jika/lainnya jika`, `selama`, `ulang`, `fungsi`, `coba`, `pilih`, serta penutup bernama.
- Pengujian eksternal memproses 7 source (lexer, parser, seed, dan 4 contoh) serta memverifikasi penolakan penutup blok salah dan galat lexer.
- Binary compiler/VM bootstrap dibangun ulang ke 16 target lintas OS/CPU yang sama; ini bukan berarti backend native program Unicorn tersedia pada semua target.
- Go masih menjadi bootstrap tahap-0; parser ekspresi, semantic analyzer, IR, VM, backend, dan self-hosting penuh belum selesai.


## 26.0.0-bootstrap.6

- Memperluas `bibit/parser.un` dengan Pratt parser ekspresi rekursif.
- Menambahkan AST ekspresi untuk literal, nama, unary/binary, panggilan fungsi, literal larik, indeks, dan akses anggota.
- Menyimpan daftar argumen/elemen melalui tautan agar ukuran argumen tidak dibatasi slot tetap.
- Menghubungkan akar AST ekspresi ke AST pernyataan untuk deklarasi (`buat`, `tetap`, `bersama`), penugasan (`ubah` dan langsung), keluaran, pemanggilan fungsi sebagai pernyataan, pengembalian, kegagalan, dan kondisi utama `jika`/`selama`.
- Menambahkan parsing kondisi setiap cabang `lainnya jika` dan diagnostik ekspresi yang tidak lengkap.
- Menambahkan pengujian eksternal Pratt 13 kasus, parser struktur 3 kasus, pernyataan ekspresi 1 kasus, dan kompatibilitas 1 kasus; semua berada di luar direktori proyek.
- Seed menampilkan jumlah node AST pernyataan dan ekspresi.

Batasan: parsing header fungsi/parameter, rentang `ulang`, seluruh bentuk pernyataan, semantic analyzer, IR, VM produksi, dan backend belum dipindahkan dari Go. VM Go tetap menjalankan seed. Self-hosting belum tercapai.


## 26.0.0-bootstrap.7

- Menambahkan `bibit/semantic.un`, Semantic Analyzer tahap-1 yang ditulis dalam VieUnicorn dan dijalankan melalui seed bootstrap.
- Memperketat parser header `fungsi` dan `bakal`: tanda kurung, koma, nama parameter, parameter duplikat, batas delapan parameter, dan bentuk tipe parameter diperiksa.
- Memperluas `ps_ast` menjadi tujuh slot per pernyataan; slot metadata tambahan menyimpan jumlah parameter fungsi atau deklarasi `bakal`. AST ekspresi tetap memakai enam slot.
- Memeriksa fungsi ganda/bersarang, deklarasi `bakal` tanpa definisi atau jumlah parameter yang tidak cocok, jumlah argumen pemanggilan fungsi yang dikenal, deklarasi variabel global ganda, serta konteks `kembalikan`, `berhenti`, dan `lanjut`.
- Menambahkan 20 pengujian eksternal semantic/parser untuk kasus valid dan input yang wajib ditolak.
- Memperbarui seed `bibit/sumber.un` agar menjalankan lexer, parser Pratt/struktur, dan semantic analyzer.

Batasan: analisis tipe, resolusi variabel lokal/parameter, cakupan simbol lengkap, analisis aliran kontrol menyeluruh, dan AST untuk seluruh bentuk pernyataan belum tersedia dalam seed. Compiler produksi tetap memakai frontend Go; IR writer/reader, VM, dan backend juga masih Go. Go tetap menjadi bootstrap sementara dan self-hosting belum tercapai.


## 26.0.0-bootstrap.8

- Meningkatkan `bibit/semantic.un` menjadi Semantic Analyzer tahap-2 dalam VieUnicorn.
- Menambahkan simbol parameter lokal, variabel lokal/global, dan scope dasar yang diturunkan dari rentang token node AST.
- Memeriksa nama yang belum dideklarasikan, urutan deklarasi, shadowing pada blok bersarang, duplikasi dalam scope yang sama, dan kebocoran nama keluar blok.
- Memeriksa assignment ke konstanta serta kompatibilitas tipe dasar `teks`/`desimal` pada deklarasi, parameter, argumen fungsi, assignment, dan `kembalikan`.
- Menambahkan pemeriksaan operator aritmetika untuk menolak operasi numerik terhadap teks/larik yang tidak didukung.
- Mempertahankan layout AST tujuh slot per pernyataan dan enam slot per ekspresi; nama parameter dibaca langsung dari token header.
- Seed tahap-4 menjalankan lexer, parser, dan Semantic Analyzer tahap-2.
- Pengujian eksternal semantic tahap-2: 40/40 lulus; regresi Go test/vet, contoh program, build/run `.uobj`, dan ELF x86-64 dijalankan kembali. Matriks cross-build 16/16 target berhasil dibuat. Memperbaiki pemeriksaan target pada otomasi cross-build agar tidak salah mendeteksi target yang valid ketika `pipefail` aktif.

Batasan: cabang `lainnya` belum menjadi scope AST tersendiri; loop variable `ulang`, scope catch, tipe larik/objek lengkap, return-path, import verification, IR writer/reader, VM produksi, dan backend masih bergantung pada bootstrap Go. Self-hosting belum tercapai.

## 26.0.0-bootstrap.9

- Memisahkan cabang `lainnya` dan `lainnya jika` menjadi node AST tersendiri dengan rentang/scope masing-masing; scope cabang tidak bocor ke luar.
- Mem-parsing header `ulang nama dari awal sampai akhir`, menautkan dua ekspresi batas dalam node `rentang`, dan membuat simbol iterator yang hanya terlihat selama loop.
- Memperbaiki parser `coba`: `kalau_gagal nama` kini wajib, membentuk node `tangkap`, dan mengikat nama kode kegagalan hanya pada scope catch.
- Mem-parsing properti `objek` sebagai node AST properti dengan ekspresi nilai, simbol objek, serta pemeriksaan resolusi nama nilai properti.
- Menambahkan peta lokasi token baris/kolom pada lexer tanpa mengubah layout token dua-slot; parser dan beberapa diagnostik semantik menampilkan lokasi sumber. Kolom dihitung berbasis byte.
- Mempertahankan AST pernyataan tujuh-slot dan AST ekspresi enam-slot.
- Pengujian eksternal Bootstrap 8 dipakai sebagai regresi: 40/40 lulus. Pengujian baru Bootstrap 9: 23/23 lulus. `go test ./...` dan `go vet ./...` lulus.
- Tiga binary bootstrap rilis dibangun ulang: Linux x86-64, Linux ARM64, dan Android ARM64. Matriks 16 target yang pernah dibangun pada Bootstrap 8 tidak diklaim sebagai verifikasi penuh Bootstrap 9.

Batasan: diagnostik semantik menunjuk awal pernyataan, belum selalu posisi token yang tepat. Tipe objek/larik, pemeriksaan semua aturan objek, seluruh konstruksi AST, IR writer/reader, VM produksi, dan backend masih belum dipindahkan ke seed. Compiler produksi tetap menggunakan frontend Go; seed dijalankan di VM bootstrap Go. Self-hosting belum tercapai.


## 26.0.0-bootstrap.10

- Menambahkan `bibit/ir_writer.un`, IR Writer awal yang ditulis dalam VieUnicorn.
- Writer menjalankan parser struktur/Pratt dan Semantic Analyzer sebelum menulis artefak; input yang gagal parse atau semantic ditolak.
- Menambahkan format perantara `UNICORN26-SEED-IR` 0.1.0 dengan skema `flat-ast-v1`: metadata sumber, node pernyataan 9-slot, node ekspresi 5-slot, indeks referensi, dan peta lokasi token.
- Menambahkan pengujian eksternal untuk penulisan artefak, identitas/skema, metadata node, lokasi token, keberadaan node fungsi/ekspresi, dan penolakan sumber yang gagal semantic.
- Format `.uir` ini **bukan** `.uobj` produksi, belum memiliki reader seed, dan belum bisa dijalankan oleh VM. IR writer/reader `.uobj` produksi tetap di Go.

Batasan: implementasi seed bergantung pada VM dan builtin I/O bootstrap Go; format belum memuat instruksi executable atau target-specific lowering, belum SHA-256, dan belum self-hosting.


## 26.0.0-bootstrap.20

- Menambahkan `bibit/ir_vm.un`, VM-0 stack-based yang membaca CFIR-0 hasil Bootstrap 19 tanpa memutasi stream.
- Mendukung literal integer/teks/boolean, variabel, deklarasi typed dasar, aritmetika, perbandingan dasar, logika/bit, output, `JUMP`, `JUMP_IF_FALSE`, `RETURN`, dan `HALT`.
- Menambahkan preflight untuk menolak opcode yang belum didukung sebelum eksekusi, batas satu juta langkah, deteksi stack dan PC, nama variabel tidak dikenal, konstanta, serta pembagian nol.
- Menambahkan pengujian VM-0 27/27 dan menjalankan ulang regresi B16–B19: 91/91 lulus pada host.
- Memperbarui binary bootstrap untuk Linux x86-64, Linux ARM64, dan Android ARM64. Build Android merupakan cross-build; eksekusi pada perangkat fisik masih perlu divalidasi oleh pengguna.
- VM-0 masih berjalan di atas Go bootstrap. Proyek belum self-hosting, `.uobj` produksi belum diganti, dan fitur fungsi/call-frame, koleksi, objek, iterator, dan exception belum didukung VM-0.


## 26.0.0-bootstrap.21

- Menambahkan `bibit/ir_value.un`, arena nilai runtime bertag dengan tag `KOSONG`, `ANGKA`, `TEKS`, dan `BOOLEAN`.
- Nilai direpresentasikan sebagai handle (indeks arena + 1); tag dan payload disimpan pada tabel paralel. Nilai immutable selama satu eksekusi dan arena di-reset untuk eksekusi berikutnya.
- Menghubungkan tagged value ke VM-0: stack dan tabel variabel menyimpan handle, `LOAD_NAME`/`STORE_NAME` mempertahankan tag, dan `PRINT` memakai formatter nilai.
- Menambahkan validasi tipe untuk unary/binary op, equality bertipe, truthiness, konversi eksplisit ke teks, konkatenasi `ADD` saat salah satu operand teks, serta diagnostik pembagian nol dan operand bertipe salah.
- Batas arena 65.536 handle per eksekusi. Tag koleksi/objek/fungsi belum diaktifkan; GC, decimal literal, range loop, call-frame, dan VM `.uobj` produksi tetap belum tersedia.
- Tes B21 46/46; regresi B16–B20 118/118; total B16–B21 164/164 lulus pada host Linux. `go test ./...` dan `go vet ./...` lulus.
- Binary Linux x86-64, Linux ARM64, dan Android ARM64 dibangun; Android ARM64 adalah cross-build dan perlu verifikasi langsung di Termux.
- Batas bootstrap tetap berlaku: `unicorn26 run` memakai frontend/runtime Go produksi; source VM/value seed masih dieksekusi melalui Go tahap-0; self-hosting belum tercapai.


## 26.0.0-bootstrap.22

- Menambahkan `bibit/ir_function.un` sebagai Function Runtime seed dan memperluas `bibit/ir_vm.un` untuk `CALL_NAME`, parameter lokal, nested call, rekursi, `RETURN`, serta `RETURN_VOID`.
- Menambahkan format stream runtime CFIR-1: body fungsi ditempatkan pada rentang instruksi kontigu setelah main stream; jalur exit utama melompat ke satu HALT final.
- Menambahkan tabel descriptor fungsi (maksimum delapan parameter) dan call-frame (return PC, operand stack base, variable base, scope base), dengan batas kedalaman 128.
- Memperketat verifier untuk target CALL_NAME, kecocokan arity, rentang fungsi kontigu/non-overlap, terminator, opcode fungsi, serta branch internal. CFIR-0 asli dipulihkan sesudah eksekusi dan diuji tidak termutasi.
- Pengujian B22: 34/34; regresi B16–B21: 164/164; total B16–B22: 198/198 lulus pada host Linux.
- `go test ./...` dan `go vet ./...` diperiksa; binary Linux x86-64, Linux ARM64, dan Android ARM64 dibangun ulang serta SHA-256 diverifikasi. Android ARM64 adalah cross-build sampai diuji langsung di Termux.
- Batasan: source-level deklarasi `fungsi` masih ditolak CFG-0 dan belum otomatis di-lower ke descriptor CFIR-1; `CALL_VALUE`, closure, koleksi/objek, iterator range, exception, dan VM `.uobj` produksi belum didukung. Go tetap bootstrap tahap-0; self-hosting belum tercapai.


## 26.0.0-bootstrap.23

- Menambahkan source-level function lowering: deklarasi fungsi dari AST dipisah ke view AST utama dan view body fungsi, lalu digabung menjadi CFIR-1 B22.
- Mendukung fungsi bernama, prototype/forward-call, nested call, rekursi, IF/ELSE dalam fungsi, WHILE, dan implicit `RETURN_VOID` untuk subset VM.
- AST Reader dipulihkan setelah kompilasi; branch lokal fungsi direlokasi ke indeks global CFIR-1.
- Suite B23 20/20; regresi B16–B23 218/218 lulus pada host. Android ARM64 tetap perlu uji fisik setelah cross-build.
- Batas: CALL_VALUE, closure, array/objek, range iterator, exception, dan builtin penuh belum didukung.

## 26.0.0-bootstrap.24

- Memperkuat semantic contract fungsi: signature prototype/definisi mencocokkan tipe hasil dan tipe parameter; pemanggilan memeriksa tipe argumen; fungsi bertipe wajib memiliki return bernilai di semua jalur yang dianalisis.
- Analisis return mencakup alur berurutan, IF/ELSE-IF/ELSE, dan IF bertingkat; loop tidak dianggap menjamin return.
- Suite B24 22/22; total B16–B24 240/240 lulus pada host.
- Batas: TRY/SWITCH return-path belum lengkap; semantic seed dan VM masih berjalan di atas bootstrap Go.

## 26.0.0-bootstrap.25

- Menambahkan `bibit/ir_object.un` dengan tagged object value (tag 4), arena objek/property, nested object builder, lookup/update property, dan diagnostik handle/sifat tidak sah.
- Menghubungkan `OBJECT_BEGIN`, `OBJECT_FIELD`, `OBJECT_END`, `DEFINE_OBJECT`, dan `MEMBER_GET` ke VM-0 serta Function Runtime CFIR-1.
- Mengaktifkan `CMP_SIMILAR`, `CMP_NEAR`, `CMP_EXACT` sesuai kontrak operator objek; perbandingan exact tidak bergantung urutan properti.
- Menambahkan preflight verifier untuk pasangan OBJECT_BEGIN/OBJECT_FIELD/OBJECT_END sebelum program dieksekusi.
- Suite B25 24/24; regresi B16–B24 240/240; total B16–B25 264/264 lulus pada host. `go test ./...`, `go vet ./...`, dan tiga build binary diperiksa.
- Linux x86-64, Linux ARM64, dan Android ARM64 dibangun; Android ARM64 masih cross-build sampai diuji pada perangkat Termux.
- Batas: array/index, assignment properti, GC, iterator, CALL_VALUE/closure, exception, dan VM `.uobj` produksi belum didukung. Go tetap bootstrap tahap-0.


## 26.0.0-bootstrap.27

- Menambahkan penulisan elemen larik source-level melalui `ubah data[indeks] = nilai` dan bentuk assignment langsung `data[indeks] = nilai`.
- Menambahkan opcode VIR-0/CFIR `INDEX_SET` dengan stack contract tiga operand dan delta `-3`.
- Memvalidasi tag larik, indeks angka bulat, batas indeks, dan handle nilai sebelum mutasi slot.
- Memperluas dukungan ke indeks bertingkat dan body fungsi source-level B23.
- Preflight menolak metadata `INDEX_SET` yang tidak kanonis sebelum VM mengeksekusi instruksi.
- Menjaga assignment nama sederhana `STORE_NAME`; assignment properti objek tetap ditolak eksplisit.
- Validasi host: suite B27 22/22; regresi B16–B26 292/292; total 314/314; `go test ./...`, `go vet ./...`, build Linux x86-64/Linux ARM64/Android ARM64 lulus.
- Binary Android ARM64 adalah cross-build host; validasi eksekusi langsung pada Termux masih diperlukan. Go tetap bootstrap tahap-0, bukan klaim self-hosting.
