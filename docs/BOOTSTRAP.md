# Status bootstrap dan batas implementasi

> Catatan snapshot: bagian B28 di bawah mencatat checkpoint dan hasil validasi yang pernah dilaporkan selama pengembangan. Beberapa skrip harness serta dokumen checkpoint historis yang disebut pada catatan lama tidak disertakan dalam arsip ini. Perintah pengujian yang dapat dijalankan ulang dari snapshot sekarang adalah `make test`, `make examples`, dan `make build-native-runner`; jangan menganggap semua angka historis sebagai hasil tes ulang dari skrip yang tidak tersedia.

Pencipta dan pengembang: **Rasya**.

## Bootstrap yang benar-benar tersedia

Compiler bootstrap tahap-0 ditulis dalam Go tanpa dependensi pihak ketiga. Paket binary dasar B25 mencakup Linux x86-64, Linux ARM64, dan Android ARM64; patch B26 menyertakan binary Android ARM64 hasil cross-build host, tetapi belum diverifikasi langsung di perangkat Termux. Matriks 16 target pernah berhasil di-cross-build pada Bootstrap 8; matriks penuh tersebut tidak diklaim sebagai validasi ulang untuk paket Bootstrap 19. Ini bukan klaim bahwa Go adalah bahasa final implementasi compiler. Compiler memproses subset sumber Gaya A, membangun AST, menulis `.uobj` portabel, dan menjalankan program melalui VM. Backend native ELF Linux x86-64/ARM64 juga tersedia untuk pernyataan `cetak` teks literal tanpa impor.

`bibit/lexer.un` adalah lexer tahap-1, `bibit/parser.un` adalah parser struktur + Pratt tahap-3, dan `bibit/semantic.un` adalah Semantic Analyzer tahap-3 yang ditulis dalam VieUnicorn. Seed `bibit/sumber.un` memuat keempat komponen itu melalui VM bootstrap. AST seed kini merekam cabang `lainnya`/`lainnya jika`, header perulangan rentang `ulang` beserta iterator, binding `kalau_gagal`, properti `objek`, dan peta lokasi token baris/kolom. Semantic tahap-3 memisahkan scope cabang/tangkap, mengikat iterator/objek, dan memeriksa ekspresi properti serta batas rentang. Sistem tipe seed tetap terbatas. AST produksi penuh, IR writer/reader `.uobj`, VM produksi, dan backend masih berada pada tahap bootstrap Go; proyek belum self-hosting. `bibit/ir_writer.un` menulis format AST datar `UNICORN26-SEED-IR` 0.1.0 (`.uir`); `bibit/ir_reader.un` membaca format tersebut, `bibit/ir_graph.un` memvalidasi relasi graph, dan `bibit/ir_transform.un` menyediakan overlay constant folding awal tanpa mengubah AST sumber, `bibit/ir_verify.un` memvalidasi bentuk node serta membuat fingerprint struktural kanonis, dan `bibit/ir_lower.un` menurunkan AST yang lolos verifikasi ke instruksi VIR-0 berbasis stack. `bibit/ir_vir_verify.un` memvalidasi ulang struktur instruksi VIR-0 tanpa mutasi. Bootstrap 18 membangun CFG-0, dan Bootstrap 19 menghasilkan CFIR-0 serta menyelesaikan relocation jump ke indeks instruksi CFIR. Bootstrap 20 menambahkan VM-0 seed yang membaca CFIR-0 secara read-only untuk subset instruksi. Bootstrap 21 menambahkan `bibit/ir_value.un`, arena bertag KOSONG/ANGKA/TEKS/BOOLEAN yang kini dipakai stack dan tabel variabel VM. Bootstrap 22 menambahkan Function Runtime B22 pada `bibit/ir_function.un`: descriptor fungsi, CALL_NAME, parameter lokal, call-frame, nested call, rekursi, RETURN, dan RETURN_VOID. Bootstrap 23 kemudian menghubungkan deklarasi fungsi source-level ke CFIR-1 untuk subset opcode VM, sedangkan Bootstrap 24 memperkuat pemeriksaan signature prototype, tipe argumen/hasil, dan return-path fungsi bertipe. Bootstrap 25 menambahkan tag OBJEK, arena properti, builder bertingkat, MEMBER_GET, dan CMP_SIMILAR/CMP_NEAR/CMP_EXACT. Bootstrap 26 mengaktifkan tag LARIK, MAKE_ARRAY, INDEX_GET, serta builtin larik/larik_desimal terbatas. Bootstrap 27 kemudian mengaktifkan assignment indeks larik melalui INDEX_SET. Range loop pada VM, CALL_VALUE/closure, exception, dan VM produksi tetap belum didukung; VM seed masih dijalankan oleh interpreter Go tahap-0. Seluruhnya tetap pipeline seed, bukan pengganti parser, IR `.uobj`, VM produksi, atau backend Go. Format `.uir` tidak kompatibel dengan `.uobj` produksi dan tidak dijalankan langsung oleh VM produksi. Detail dan batasan ada di `docs/SEED-PARSER.md`, `docs/SEED-IR-LOWER.md`, `docs/SEED-IR-VIR-VERIFY.md`, `docs/SEED-IR-VM.md`, `docs/SEED-IR-VALUE.md`, `docs/SEED-IR-OBJECT.md`, `docs/SEED-IR-ARRAY.md`, dan `docs/MIGRASI-GO.md`.

## Belum selesai

1. Self-hosting penuh: semantic/type analysis lengkap, IR, runtime, dan backend masih harus ditulis dalam VieUnicorn, lalu melewati bootstrap berulang.
2. Perluasan backend native x86-64/ARM64 dari subset `cetak` teks literal menjadi seluruh bahasa.
3. Android PIE native, PE/COFF Windows, dan Mach-O macOS.
4. ABI/calling convention umum, object writer/linker penuh, relokasi, dan debug symbols.
5. IR seed `.uir` mempunyai Writer, Reader, graph, overlay transformasi, VIR-0, CFG-0, CFIR-0, dan VM-0 subset CFIR-0. VM-0 belum mengeksekusi `.uir` atau VIR-0 secara langsung, belum kompatibel dengan `.uobj` produksi, serta belum mendukung seluruh opcode CFIR.
6. Port penuh 441 modul pustaka. Saat ini manifest mempertahankan semua nama dan API yang berhasil diinventarisasi; runtime hanya menyediakan subset parsial.
7. Utas, atomik, alokasi memori terkelola, objek kompleks, refleksi, dan API perangkat keras/OS belum tersedia secara penuh.

## Prinsip migrasi

- Sintaks publik tidak boleh berubah dari `SINTAKS.md` tanpa revisi kontrak eksplisit.
- Tidak boleh membuat stub yang diam-diam mengembalikan nol untuk fungsi pustaka yang belum ada.
- Setiap modul mendapat status `runtime-partial` atau `catalogued-pending`.
- Implementasi baru harus ditulis dari awal dan statusnya ditingkatkan hanya setelah semua API publik modul itu tersedia.
- Pengujian berada di luar folder `unicorn26`; laporan terpisah di `PENGUJIAN-UNICORN26.md`.

## Dukungan host bootstrap lintas perangkat

Bootstrap Go murni dapat di-cross-build untuk beberapa kombinasi GOOS/GOARCH. Daftar ID dan batasannya ada pada `docs/PLATFORM.md` serta perintah `unicorn26 targets`. Ini hanya memperluas host compiler/VM, bukan mengubah output `.uobj` menjadi kode mesin native.

## Bootstrap 14 — IR Transform

`bibit/ir_transform.un` menambahkan pass transformasi overlay. Pass menyalin tabel Reader, melipat literal integer/boolean/teks yang aman, menonaktifkan subtree yang terserap, lalu memvalidasi ulang graph overlay. AST Reader dan `.uir` sumber tetap tidak berubah. Dukungan desimal, evaluasi nama/variabel, dead-code elimination, SSA, `.uobj` lowering, dan eksekusi `.uir` belum termasuk. Lihat `docs/SEED-IR-TRANSFORM.md`.

## Bootstrap 15 — IR Verifier & Canonical Fingerprint

`bibit/ir_verify.un` berjalan setelah Reader dan Graph. Modul memeriksa bentuk node expression (kind, jumlah/posisi operand, operator, dan child node objek), memeriksa hubungan jenis statement dengan expression-root, lalu menghitung fingerprint setiap expression secara iteratif postorder. Encoding fingerprint menyertakan panjang kind/text, jumlah edge, dan fingerprint anak sesuai urutan edge. Hasil memakai `hash_djb2`, bersifat deterministik untuk struktur yang sama, dan bukan hash kriptografis. Modul tidak mengubah AST Reader ataupun berkas `.uir`. Lihat `docs/SEED-IR-VERIFY.md`.


## Bootstrap 16 — IR Lowering & VIR-0

Bootstrap 16 menambahkan lowerer seed `bibit/ir_lower.un`. Lowerer menjalankan ulang verifier B15 dan menghasilkan tabel instruksi VIR-0 tujuh slot. Instruksi membawa opcode, operand, immediate, jejak statement/expression, token sumber, dan tinggi stack. Tes memeriksa underflow, keseimbangan stack, cakupan expression, determinisme, serta penolakan assignment indeks/properti. Marker percabangan, perulangan, fungsi, exception, dan switch masih belum mempunyai jump offset/basic block. Selector/case `pilih` belum tersimpan dalam AST seed dan ditandai secara eksplisit sebagai belum tersedia. VIR-0 bukan bytecode final, `.uobj`, atau VM. Lihat `docs/SEED-IR-LOWER.md` dan `docs/SEED-IR-VIR-VERIFY.md`.


## Bootstrap 17 — VIR-0 Verifier

Bootstrap 17 menambahkan verifier independen `bibit/ir_vir_verify.un` setelah lowerer B16. Pemeriksaan merekonstruksi perubahan stack berdasarkan kontrak opcode, memvalidasi batas dan kepemilikan referensi AST, konsistensi token sumber, rentang kontigu setiap statement, immediate/operand dasar, maksimum stack, serta keberadaan tepat satu `HALT` pada akhir stream. Verifier tidak memutasi instruksi. Ini belum merupakan verifier bytecode produksi, belum membentuk CFG/basic block, dan belum menjalankan VIR-0. Lihat `docs/SEED-IR-VIR-VERIFY.md`.


## Bootstrap 18 — Control Flow Graph (CFG-0)

Bootstrap 18 menambahkan `bibit/ir_cfg.un`. Setiap statement menjadi basic block yang memetakan rentang VIR-0 terverifikasi. Pass membentuk block sintetis `ENTRY`/`EXIT` dan edge `FALLTHROUGH`, `TRUE`, `FALSE`, `ELSE`, `LOOP_TRUE`, `LOOP_FALSE`, `BREAK`, `CONTINUE`, serta `EXIT`. Verifier memeriksa endpoint, pemetaan rentang, dan keterjangkauan dari ENTRY. Target edge masih berupa ID block; belum ada alamat instruksi. Konstruk fungsi, deklarasi fungsi, exception, dan switch tetap ditolak eksplisit pada CFG-0. Lihat `docs/SEED-IR-CFG.md`.

## Bootstrap 19 — CFIR-0 Jump Resolution

Bootstrap 19 menambahkan `bibit/ir_jump.un`. Pass membangun stream kontrol terpisah CFIR-0 dari VIR-0 dan CFG-0 tanpa memutasi keduanya. Urutan fisik CFIR adalah ENTRY, statement block, lalu EXIT. Terminator `JUMP`/`JUMP_IF_FALSE` mewakili cabang biasa dan bersyarat; `ITER_NEXT` menjadi terminator sementara untuk rentang `ulang`. Relocation menghubungkan branch ke ID block dan diselesaikan menjadi indeks instruksi CFIR. Record CFIR memiliki stride 9, sedangkan relocation stride 4. Nilai offset ini adalah indeks instruksi CFIR, bukan byte offset dan bukan alamat mesin. `RETURN`/`THROW` dipertahankan sebagai terminator. Verifier juga menolak relocation yang tidak cocok dengan edge CFG sumber. Tes B19 mencakup 26 pemeriksaan. Lihat `docs/SEED-IR-JUMP.md`.

## Bootstrap 20 — VM-0 untuk CFIR-0

Bootstrap 20 menambahkan `bibit/ir_vm.un`, VM seed berbasis stack yang membaca stream CFIR-0 hasil B19 tanpa memutasinya. VM-0 memverifikasi CFIR sebelum eksekusi, memeriksa seluruh opcode lebih dahulu, menjaga stack serta tabel variabel, menyelesaikan `JUMP`/`JUMP_IF_FALSE`, dan memiliki batas satu juta langkah. Subset yang didukung mencakup literal integer kanonis, teks, boolean, nama/variabel, deklarasi dan assignment, aritmetika dasar, perbandingan dasar, logika/bit, `PRINT`, `POP`, `NOP`, `RETURN`, dan `HALT`. `DECLARE_TYPED` mendukung tipe `teks` dan `desimal` untuk nilai yang telah ada.

VM-0 secara sengaja menolak opcode yang belum diimplementasikan sebelum menjalankan program: `MAKE_RANGE`/`ITER_NEXT`, pemanggilan fungsi/builtin/nilai, array/range, indeks/properti/objek, perbandingan objek khusus, dan exception. Literal angka yang didukung saat ini adalah integer kanonis; decimal literal, call-frame, fungsi, iterator, dan koleksi menjadi tahap lanjutan. VM-0 masih dijalankan oleh interpreter Go bootstrap tahap-0. Ini membuktikan bahwa implementasi VM seed sudah mulai ditulis dalam VieUnicorn, bukan bahwa Go telah dilepas atau proyek telah self-hosting. Tes B20 mencakup 27 pemeriksaan; regresi B16–B19 tetap lulus 91/91 pada host. Lihat `docs/SEED-IR-VM.md`.


## Bootstrap 21 — Tagged Value Runtime

Bootstrap 21 menambahkan `bibit/ir_value.un`. Setiap nilai diwakili handle arena dengan tag dan payload yang terpisah. Tag aktif adalah `KOSONG`, `ANGKA`, `TEKS`, dan `BOOLEAN`; handle dimulai dari 1, nilai immutable selama satu run, dan arena di-reset saat VM berjalan lagi. Stack dan variabel VM-0 menyimpan handle bertag. Operasi numerik memeriksa tipe, `ADD` mendukung konkatenasi jika operand teks, equality membedakan tag, dan truthiness/formatting mengikuti tipe. Kapasitas arena dibatasi 65.536 handle.

Suite B21: 46/46 lulus pada host. Regresi B16–B20: 118/118; total B16–B21: 164/164. Tag array/object/function belum diaktifkan; decimal literal, GC, call-frame, range iterator, exception, dan VM produksi masih pekerjaan berikutnya. `unicorn26 run` tetap memakai runtime Go produksi, sedangkan source VM dan value seed dieksekusi oleh Go tahap-0. Ini belum self-hosting. Lihat `docs/SEED-IR-VALUE.md`.


## Bootstrap 22 — Function Runtime dan Call-Frame

Bootstrap 22 menambahkan `bibit/ir_function.un` serta memperluas `bibit/ir_vm.un`. Fungsi dicatat dalam descriptor ber-stride 12: nama, entry, akhir eksklusif, jumlah parameter, dan slot nama parameter (maksimum delapan). Body fungsi merupakan rentang CFIR-1 yang ditambahkan setelah program utama; rentang wajib kontigu, tidak tumpang tindih, seluruh instruksi harus dimiliki descriptor, dan setiap fungsi harus berakhir dengan `RETURN` atau `RETURN_VOID`. Exit program utama diubah menjadi `JUMP` menuju satu `HALT` final agar body fungsi tidak dieksekusi sebagai fallthrough.

`CALL_NAME` menyelesaikan nama ke entry fungsi dan memeriksa jumlah argumen sebelum VM mulai. Call-frame ber-stride 5 menyimpan ID fungsi, return PC, basis operand stack, basis tabel variabel, serta basis scope. Parameter dibuat sebagai variabel lokal dan dapat men-shadow variabel global; frame mengembalikan batas variabel/scope/stack ketika fungsi return. Nested call dan rekursi didukung; batas kedalaman call-frame 128. `RETURN_VOID` mendorong tagged value `KOSONG` sebagai hasil fungsi. Target branch internal fungsi harus tetap di dalam rentang fungsi. Verifier menolak opcode yang tak dikenal, target CALL_NAME yang salah, arity tidak cocok, rentang fungsi tumpang tindih/berlubang, dan target branch keluar rentang.

B22 belum mengubah CFG-0: deklarasi source-level `fungsi` masih ditolak eksplisit oleh CFG-0 dan belum otomatis diturunkan menjadi descriptor/body CFIR-1. Body fungsi B22 saat ini dibangun melalui API seed (`ir22_fungsi_mulai`, `ir22_emit_instruksi`, `ir22_fungsi_selesai`). `CALL_VALUE`, closure, nilai fungsi first-class, array/object, range iterator, exception, GC, serta runtime/compiler `.uobj` produksi belum didukung. Go tetap menjadi bootstrap tahap-0 dan proyek belum self-hosting.

Suite B22 memiliki 34 pemeriksaan. Regresi B16–B21 tetap 164/164; total B16–B22 198/198 lulus pada host Linux B22. Android ARM64 merupakan cross-build sampai binary dipasang dan diuji langsung di Termux. Lihat `docs/SEED-IR-FUNCTION.md`.


## Bootstrap 23 — Source-Level Function Lowering

Bootstrap 23 menambahkan `bibit/ir_source_function.un`. Modul ini mengambil deklarasi fungsi dari AST Writer/Reader, membuat view AST `UTAMA` untuk program utama dan view `FUNGSI` untuk setiap body, memadatkan ulang expression graph/argumen, lalu menjalankan tiap view melalui verifier, B16 Lowering, VIR-0 Verifier, B18 CFG, dan B19 CFIR-0. Main dan body fungsi digabungkan menjadi CFIR-1 lewat Function Runtime B22. Target branch lokal fungsi direlokasi ke indeks instruksi global CFIR-1. `CALL_BUILTIN` yang merujuk fungsi user terdaftar dipromosikan menjadi `CALL_NAME`; body yang jatuh ke akhir diberi `RETURN_VOID`. AST asli Reader dipulihkan setelah kompilasi, dan maksimum stack dijaga lintas view.

Suite B23 mencakup 20 pemeriksaan source function: deklarasi/parameter, `CALL_NAME`, AST restoration, prototype dan forward-call, nested call, recursion dengan conditional branch, implicit `RETURN_VOID`, `WHILE`/local variable, arity mismatch, serta penolakan builtin dan range opcode yang belum didukung. B16–B23 berjumlah 218/218 lulus pada binary rilis Linux B23. `go test ./...`, `go vet ./...`, serta build Linux x86-64, Linux ARM64, Android ARM64 lulus. Android ARM64 masih berstatus cross-build sampai dipasang dan diuji langsung di Termux.

B23 belum mendukung `CALL_VALUE`, closures, nested function declarations, arrays/objects, range iterator, exception, dan seluruh builtin. Ini merupakan seed source-lowering yang masih dieksekusi melalui bootstrap Go tahap-0, bukan compiler produksi self-hosted. Go tetap dibutuhkan hingga bootstrap berulang dan reproduksibilitas compiler lulus. Lihat `docs/SEED-IR-SOURCE-FUNCTION.md`.


## Bootstrap 24 — Function Semantic Contract

Bootstrap 24 memperkuat `bibit/semantic.un` sebagai gerbang sebelum source-level function lowering B23. Prototype `bakal` dan definisi `fungsi` kini dicocokkan berdasarkan jumlah parameter, tipe hasil, dan tipe parameter sesuai urutan; nama parameter boleh berbeda. Pemanggilan dengan tipe argumen statis yang tidak cocok ditolak sebelum lowering. Fungsi dengan anotasi hasil `teks` atau `desimal` harus memberikan ekspresi pada setiap `kembalikan` dan setiap jalur yang dianalisis harus mencapai return bernilai. Analisis alur mencakup pernyataan berurutan, `jika`/`lainnya jika`/`lainnya`, serta `jika` bertingkat. `selama` dan `ulang` tidak dianggap menjamin return karena dapat berjalan nol kali; `coba` dan `pilih` belum masuk analisis return-path lengkap.

Suite B24 berisi 22 tes. Regresi B16–B23 tetap lulus 218/218; total B16–B24 adalah 240/240 pada binary Linux B24. `go test ./...`, `go vet ./...`, build Linux x86-64, Linux ARM64, dan Android ARM64 serta checksum rilis diperiksa. Android ARM64 tetap berstatus cross-build sampai dipasang dan diuji langsung di Termux. Semantic seed B24 dan source lowering B23 tetap dijalankan melalui Go bootstrap; compiler produksi belum diganti dan self-hosting belum tercapai. Lihat `docs/SEED-IR-FUNCTION-SEMANTIC.md`.


## Bootstrap 25 — Object Runtime

Bootstrap 25 menambahkan `bibit/ir_object.un` dan menghubungkannya dengan `bibit/ir_value.un` serta `bibit/ir_vm.un`. Tagged value kini memiliki tag `OBJEK` (tag 4), dengan payload berupa ID object arena. Tabel object menyimpan nama, hingga 32 properti, dan handle Tagged Value untuk setiap nilai properti. Kapasitas arena dibatasi 2.048 objek per eksekusi; builder objek bertingkat dibatasi kedalaman 64.

VM-0 kini mengeksekusi `OBJECT_BEGIN`, `OBJECT_FIELD`, `OBJECT_END`, `DEFINE_OBJECT`, dan `MEMBER_GET`. `CMP_SIMILAR` memeriksa kecocokan properti `jenis` pada kedua objek; `CMP_NEAR` mencari sedikitnya satu pasangan nama/nilai properti yang sama; `CMP_EXACT` mewajibkan jumlah serta seluruh pasangan properti sama, tanpa bergantung urutan deklarasi. Equality `CMP_EQ` tetap membandingkan identitas handle objek. Verifier preflight memeriksa struktur builder sebelum eksekusi; sifat yang tidak ditemukan menghasilkan diagnostik.

Suite B25 berisi 24 pemeriksaan untuk arena objek, nilai bertag, pembandingan, lookup/update properti, validasi builder, source object di program utama dan fungsi, serta diagnostik sifat yang hilang. Regresi B16–B24 tetap lulus 240/240; total B16–B25 adalah 264/264 pada binary host B25. `go test ./...`, `go vet ./...`, serta build Linux x86-64, Linux ARM64, dan Android ARM64 diperiksa. Android ARM64 tetap cross-build sampai binary dipasang dan diuji langsung pada perangkat Termux.

B25 belum mengaktifkan array, index access, assignment properti, object cycles, GC, range iterator, CALL_VALUE/closure, exception, atau VM `.uobj` produksi. Arena objek/value dibersihkan saat VM memulai eksekusi berikutnya. Go tetap bootstrap tahap-0 dan proyek belum self-hosting. Lihat `docs/SEED-IR-OBJECT.md`.

## Bootstrap 26 — Array Runtime dan Index Read

Bootstrap 26 menambahkan `bibit/ir_array.un` sebagai arena larik bertag dan menghubungkannya ke `bibit/ir_value.un` serta `bibit/ir_vm.un`. Tag `5` (`LARIK`) diaktifkan secara malas ketika alokasi larik pertama terjadi; setelah `ir21_reset`, tag B21 tetap dibatasi sampai `OBJEK` (4) jika B26 belum digunakan. Arena B26 dibatasi 2.048 handle larik, 8.192 elemen per larik, dan 65.536 elemen total per eksekusi.

VM kini menjalankan `MAKE_ARRAY` untuk literal `[a, b, ...]`, `INDEX_GET` untuk akses baca `larik[indeks]`, serta `CALL_BUILTIN` terbatas untuk `larik(ukuran)` dan `larik_desimal(ukuran)`. Slot konstruktor diinisialisasi dengan nilai angka nol. Indeks wajib berupa angka dan harus berada pada rentang larik. Preflight menolak konstruktor builtin lain, arity yang salah, dan immediate `MAKE_ARRAY` di luar batas sebelum efek samping eksekusi.

Batas B26: assignment indeks `ubah daftar[i] = nilai` tetap ditolak oleh lowerer B16; `INDEX_SET`, resizable array, slice, iterator `ulang`, array nested serialization ke `.uir`/`.uobj`, GC, serta VM produksi belum didukung. `ir26_array_set` hanya dipakai internal untuk mengisi literal array, bukan instruksi source-level. Equality larik mempertahankan identitas handle, bukan deep equality. Ini merupakan perluasan VM seed, bukan perubahan implementasi runtime Go produksi dan bukan klaim self-hosting. Lihat `docs/SEED-IR-ARRAY.md`.


## Bootstrap 27 — Array Mutation & Indexed Assignment

Bootstrap 27 mengaktifkan penulisan elemen larik pada VM seed. Parser dan Semantic Analyzer sudah mengenali target `indeks`; B27 memperluas lowerer B16 agar lvalue larik diturunkan menjadi urutan `ARRAY`, `INDEX`, `VALUE`, lalu opcode `INDEX_SET`. Urutan evaluasi menghitung ekspresi larik dan indeks sebelum ekspresi nilai. Target assignment nama sederhana tetap menggunakan `STORE_NAME`; assignment properti objek masih ditolak oleh subset lowerer.

`INDEX_SET` menggunakan `operand = ""` dan `immediate = 0`, mengonsumsi tiga handle bertag dari stack (`LARIK`, indeks `ANGKA`, dan nilai), lalu tidak meninggalkan nilai pada stack. VM memanggil `ir26_array_set_value`, yang memvalidasi handle larik, tipe/posisi indeks, rentang, serta keabsahan handle nilai. Preflight B27 memvalidasi metadata `INDEX_SET` sebelum instruksi pertama dijalankan. Tidak ada resizing atau perubahan kapasitas larik.

Assignment indeks didukung pada program utama, body fungsi bernama B23, dan indeks bertingkat seperti `ubah matriks[1][0] = 77`. Penulisan di luar batas, indeks non-angka, handle non-larik, dan handle nilai tidak sah menghasilkan diagnostik. Assignment tidak menghasilkan nilai ekspresi; ia merupakan statement. Mutasi properti objek, iterator, slice, append/remove, deep equality, GC, serialisasi koleksi produksi `.uir`/`.uobj`, serta VM produksi belum termasuk.

Suite B27 berisi 22 pemeriksaan. Pada validasi host paket ini, B27 lulus 22/22 dan regresi B16–B26 lulus 292/292; total 314/314. `go test ./...`, `go vet ./...`, serta build Linux x86-64, Linux ARM64, dan Android ARM64 diperiksa. Binary Android ARM64 merupakan hasil cross-build host dan tetap harus dieksekusi langsung pada perangkat Termux sebelum rilis perangkat dinyatakan tervalidasi. Go tetap bootstrap tahap-0; B27 bukan klaim self-hosting. Lihat `docs/SEED-IR-ARRAY.md`, `docs/SEED-IR-LOWER.md`, dan `docs/SEED-IR-VM.md`.

## Checkpoint kerja B28 — Stage 0 driver dan artefak CFIR-1

Setelah baseline B27, checkpoint internal B28 menambahkan `bibit/compiler.un`
untuk mengorkestrasi pipeline seed, `bibit/ir_cfir_artifact.un` untuk menulis
serta membaca format seed `UNICORN26-SEED-CFIR` 1.2.0 (`.ucfir`), dan
`bibit/ir_source_loader.un` untuk ekspansi impor file `.un` yang relatif dan
rekursif. Loader menekan impor ganda/siklik dan membatasi kedalaman serta ukuran
input. Semantic seed juga mengizinkan fungsi merujuk global modul yang muncul
setelah definisi fungsi, tetapi tetap menolak penggunaan variabel tingkat atas
sebelum deklarasinya.

Artefak berhasil dibangun deterministik, diverifikasi, dan dijalankan dalam
proses host baru. Suite checkpoint Stage 0 saat ini lulus 13/13 pemeriksaan,
termasuk impor bersarang/siklik dan penolakan metadata artefak yang dimodifikasi.
Impor native `#masukan <standar.*>`, static loading entrypoint, host Go, serta
banyak builtin VM masih menjadi ketergantungan. Ini **belum rilis B28 dan bukan
self-hosting**. Stage 1 mandiri dan bootstrap berulang Stage 0 → Stage 1 →
Stage 2 → Stage 3 masih menjadi gerbang B28. Catatan migrasi keseluruhan berada di `docs/MIGRASI-GO.md`.

## Checkpoint kerja B28 — Seed Host Call ABI v1

Checkpoint internal berikutnya menambahkan `bibit/ir_host.un` sebagai adapter
Host Call ABI v1 (`VieUnicorn Seed Host Call ABI 1.0`). `CALL_BUILTIN` pada VM
seed kini menggunakan allowlist nama operasi dan arity yang tepat, mengonsumsi
argumen Tagged Value sesuai urutan source, lalu mendorong satu hasil Tagged
Value. Pemeriksaan nama/arity dilakukan oleh preflight stream verifier sebelum
instruksi VM dijalankan. Panggilan ke fungsi yang didefinisikan pengguna tetap
menggunakan `CALL_NAME`; promosi source-function lowering kini membedakan
builtin Host ABI dari fungsi pengguna.

Adapter v1 mencakup konstruktor/panjang larik B26, operasi teks dan konversi
angka, hash, output/input dasar, file read/write/append/size/remove/path,
argumen proses, serta waktu. Fixture membuktikan panggilan host dari body fungsi,
alias namespace `standar.*`, operasi file melalui CFIR-1, dan pembacaan argumen
proses. Hasil suite tersebut tercatat sebagai hasil validasi historis. Skrip
harness khusus B28 tidak disertakan pada snapshot ini; pemeriksaan adapter C
yang dapat dijalankan ulang tersedia melalui `make test-native-hostabi`.

Batas penting: adapter `.un` masih meneruskan panggilan ke builtin yang
didaftarkan di `internal/runtime/runtime.go`. Jadi ini merupakan kontrak dan
dispatch seed yang eksplisit, bukan syscall/libc ABI native, bukan runtime
mandiri, dan belum menghilangkan ketergantungan Go. Stage 1 yang berdiri sendiri
serta bootstrap Stage 0 → Stage 1 → Stage 2 → Stage 3 masih wajib sebelum B28
boleh dinyatakan selesai. Kontrak adapter native yang disertakan ada di
`native/hostabi/README.md`.


## Checkpoint kerja B28 — Seed Host Call ABI v2 (historis)

Host Call ABI v2 memisahkan nama builtin source dari identitas operasi runtime.
Source alias diresolusikan menjadi operation ID kanonis sebelum stream CFIR-1
baru diserialisasi. Format seed 1.1.0 menyimpan identitas ABI major/minor.
Checkpoint v2 sekarang menjadi format historis dan artefak ABI 2.x sengaja
ditolak oleh reader v3.

## Checkpoint kerja B28 — Runtime Boundary / Host Call ABI v3

Host ABI v3 mengubah hasil dispatch `CALL_BUILTIN` menjadi objek `HostCallResult-1`
dengan field `ok`, `code`, `code_name`, `message`, `value`, `operation`, dan
`capability`. VM hanya mendorong field `value` saat hasil berhasil. Jika gagal,
VM menggunakan kode error stabil (`HOST_E_OPERATION`, `HOST_E_ARITY`,
`HOST_E_STACK`, `HOST_E_TYPE`, `HOST_E_CAPABILITY`, `HOST_E_IO`, `HOST_E_VALUE`,
atau `HOST_E_INTERNAL`) untuk diagnostik yang dapat diproses mesin.

Capability menggunakan bitset internal: 1 `console.write`, 2 `console.read`,
4 `fs.read`, 8 `fs.write`, 16 `fs.metadata`, 32 `process.args`, dan 64
`clock.read`. Mask default 127 mempertahankan perilaku kompatibel. Perintah
`run-cap` dan `exec-cap` menguji kebijakan least-privilege; opcode `PRINT` juga
dikenai pemeriksaan `console.write`, bukan hanya builtin `io.write`.

Format `.ucfir` naik ke `UNICORN26-SEED-CFIR` 1.2.0 / Host ABI 3.0 dan menyimpan
`HostCallResult-1`, model capability `bitset-v1`, serta `required_host_capabilities`
yang dihitung dari instruction stream. Reader menghitung ulang nilai tersebut
dan menolak artefak yang metadata capability-nya dimanipulasi. `io.read_text`
juga dipisahkan dari `io.newline` sehingga benar-benar membaca stdin.

Catatan pengembangan menyebut suite runtime-boundary dan suite Stage 0 pada
checkpoint tersebut. Harness historisnya tidak disertakan pada snapshot ini.
Checkpoint Native Host Runtime v1 menambahkan adapter C terpisah untuk operasi
host-effectful. Tes adapter C yang tersedia pada repositori sekarang dapat
dijalankan melalui `make test-native-hostabi`; tes ini tidak membuktikan adapter
C telah dihubungkan ke VM seed. Jalur Stage 0 tetap memakai adapter Go B27.
Jadi **native adapter tersedia sebagai prototipe terpisah, belum integrasi VM,
belum Stage 1 mandiri, dan belum self-hosting**.


## Checkpoint kerja B28 — Stage 1 Native CFIR Runtime v2

Source runner C11 berada pada `native/cfir/runner.c` dan dibangun bersama
`native/cfir/json.c` serta `native/hostabi/hostabi.c`. Runtime ini membaca,
memverifikasi, dan mengeksekusi subset artefak CFIR-1 1.2.0 / Host ABI 3.0 tanpa
menautkan atau memanggil Go pada fase eksekusi. Runner dapat dibangun untuk host
saat ini dengan `make build-native-runner`. Host ABI C yang dipakai runtime
mengimplementasikan operasi host-effectful yang dijelaskan di
`native/hostabi/README.md`.

Harness Stage 1 historis yang menghasilkan fixture dari Stage 0 tidak
disertakan pada snapshot ini. Dengan demikian angka hasil pengujian harness
checkpoint tersebut tidak dihitung sebagai hasil tes yang dapat direproduksi
dari perintah yang tersedia saat ini. Eksekusi CFIR native tidak memanggil Go,
tetapi pembuatan artefak sumber tetap memerlukan jalur compiler yang sesuai.

Batas: ini adalah runtime Stage 1, bukan source compiler Stage 1. C Host ABI
sudah menyediakan operasi teks, Unicode, dan hash yang dipetakan oleh
`bibit/ir_host.un`, sedangkan array/value length ditangani runner. Paritas
edge-case belum difuzz secara menyeluruh. Self-compile `bibit/compiler.un`
belum berhasil dibuktikan; upaya setelah koreksi operator `atau` belum selesai
dalam batas waktu perintah.
B28 tetap belum self-hosting dan belum dapat menghapus Go. Lihat
`native/cfir/README.md` serta `native/hostabi/README.md` untuk detail source
runner dan adapter yang disertakan.
