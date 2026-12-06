# Migrasi Bootstrap Go menuju Self-hosting VieUnicorn

**Pencipta dan pengembang: Rasya**  
**Baseline produksi yang diunggah: 26.0.0-bootstrap.27 (B27)**  
**Checkpoint kerja B28: Stage 0 seed compiler driver dan artefak CFIR-1 `.ucfir`; belum self-hosting.**

## Keputusan arsitektur

Go dipertahankan hanya sebagai **bootstrap tahap-0** sampai compiler VieUnicorn dapat membangun ulang dirinya. Go tidak lagi menjadi bahasa implementasi tujuan. Penghapusan Go dilakukan setelah pengganti dalam VieUnicorn memiliki kesesuaian perilaku dan hasil bootstrap dapat diulang.

Tidak ada migrasi besar sekaligus. Setiap komponen dipindahkan dalam urutan yang dapat diverifikasi:

1. **Tahap 0 — Go bootstrap (aktif sementara).** Menyediakan pembaca berkas, lexer/parser referensi produksi, VM, format `.uobj`, dan perintah build agar pengembangan tetap berjalan.
2. **Tahap 1 — Lexer VieUnicorn (mulai di rilis ini).** `bibit/lexer.un` adalah implementasi lexer tahap awal yang ditulis dalam sintaks VieUnicorn. `bibit/sumber.un` memanggil lexer tersebut. Lexer mengembalikan larik datar pasangan `[jenis, nilai]` dan token `AKHIR`.
3. **Tahap 2 — Parser VieUnicorn.** Membaca token tahap 1, membangun representasi AST/IR sumber dalam struktur yang dapat diproses VieUnicorn sendiri.
4. **Tahap 3 — Semantic analyzer VieUnicorn.** Memeriksa deklarasi, fungsi, tipe, pemanggilan, alur kontrol, dan impor.
5. **Tahap 4 — IR writer/reader VieUnicorn.** Bootstrap 10 memulai Writer seed untuk serialisasi AST datar ke `UNICORN26-SEED-IR` (`.uir`). Bootstrap 11–15 menambahkan Reader, graph, overlay transformasi, verifier, dan fingerprint struktural. Bootstrap 16 menambahkan lowering AST terverifikasi menjadi Virtual Instruction Stream VIR-0 berbasis stack. Bootstrap 17 menambahkan verifier independen untuk struktur dan metadata VIR-0. Bootstrap 18 membentuk CFG-0, Bootstrap 19 menyelesaikan branch/relocation menjadi indeks instruksi pada CFIR-0, dan Bootstrap 20 menambahkan VM-0 seed untuk subset CFIR-0, Bootstrap 21 menambahkan tagged value, dan Bootstrap 22 menambahkan Function Runtime `CALL_NAME`/call-frame pada CFIR-1. VM-0 belum mengeksekusi `.uir` atau VIR-0 langsung dan belum mendukung seluruh opcode CFIR. Pipeline seed ini belum sama dengan `.uobj` produksi; tahap ini baru selesai ketika format produksi dapat ditulis/dibaca oleh VieUnicorn dan dipakai VM produksi.
6. **Tahap 5 — Runtime/VM VieUnicorn.** Memindahkan eksekusi IR dan pustaka inti secara bertahap.
7. **Tahap 6 — Backend native VieUnicorn.** Memindahkan emitter x86-64/ARM64, kemudian format objek/OS lainnya.
8. **Tahap 7 — Bootstrap berulang.** Compiler yang dibuat oleh compiler VieUnicorn harus dapat membangun ulang compiler yang sama. Hasil tahap-2 dan tahap-3 dibandingkan melalui uji bootstrap di luar direktori proyek.
9. **Tahap 8 — Penghapusan Go.** Hanya setelah semua komponen produksi memiliki pengganti, binary bootstrap murni Unicorn tersedia, dan bootstrap berulang lulus pada host yang didukung.

## Riwayat historis: Posisi Bootstrap 22

`bibit/ir_writer.un` memvalidasi sumber dengan parser dan semantic seed, lalu menulis AST datar ke JSON `UNICORN26-SEED-IR` 0.1.0 (`.uir`). `bibit/ir_reader.un`, `bibit/ir_graph.un`, `bibit/ir_transform.un`, dan `bibit/ir_verify.un` membaca, menyusun graph, mentransformasi overlay, serta memverifikasi bentuk node dan fingerprint. `bibit/ir_lower.un` menghasilkan tabel instruksi VIR-0 tujuh slot dan memeriksa stack per statement. `bibit/ir_vir_verify.un` memverifikasi opcode, referensi AST, token sumber, rentang statement, immediate/operand, dan metadata stack. `bibit/ir_cfg.un` membangun block dan edge CFG-0, lalu `bibit/ir_jump.un` menghasilkan CFIR-0 dengan terminator jump dan relocation yang diselesaikan ke indeks instruksi. `bibit/ir_value.un` menyediakan arena tagged value untuk `KOSONG`, `ANGKA`, `TEKS`, dan `BOOLEAN`; stack serta tabel variabel pada `bibit/ir_vm.un` menyimpan handle bertag. `bibit/ir_function.un` menambahkan descriptor fungsi dan rentang body CFIR-1, menyelesaikan `CALL_NAME`, serta mengelola call-frame (return PC, stack base, variable base, scope base). VM mendukung parameter hingga delapan, nested call, rekursi, shadowing parameter, `RETURN`, dan `RETURN_VOID`. Verifier memeriksa rentang fungsi kontigu dan target branch internal.

Batas VM seed tetap ada: source-level deklarasi fungsi belum otomatis diturunkan ke CFG/CFIR-1, `CALL_VALUE`/closure, range iterator, array, objek/properti, exception, GC, dan beberapa operator khusus belum didukung. B22 membangun body fungsi melalui API seed eksplisit, bukan melalui lowering deklarasi fungsi source-level. Arena nilai dibatasi 65.536 handle per run dan angka executable masih mengikuti batas integer kanonis B20. VM masih dijalankan oleh interpreter Go tahap-0. Jadi ini bukan pengganti `internal/ir/artifact.go` atau runtime produksi: format `.uobj` produksi dan VM program reguler masih dikelola Go. Parser/semantic produksi, pemuat produksi, dan backend juga tetap Go. Self-hosting belum tercapai.

## Kontrak lexer tahap 1

Masukan: satu nilai `teks` berisi sumber VieUnicorn.

Keluaran lexer: larik datar dengan susunan berulang:

`jenis, nilai, jenis, nilai, ..., "AKHIR", ""`

Jenis token yang dipakai tahap awal: `IDENT`, `ANGKA`, `TEKS`, `BARIS`, tanda kurung, kurung siku, koma, titik, operator, `GALAT`, dan `AKHIR`.

Lexer saat ini memproses angka desimal sederhana, string kutip tunggal/ganda dan escape umum, komentar `#`, baris baru, tanda operator utama, serta identifier yang mempertahankan byte UTF-8. Implementasi ini belum menyamai seluruh kontrak lexer Go: angka basis 2/8/16, posisi kolom/baris lengkap, semua kategori Unicode, dan diagnostik sumber terstruktur masih menjadi pekerjaan tahap 1.

## B28 — Stage 1 Native CFIR Runtime v2

Source Native CFIR Runner dan Native Host ABI berada pada `native/cfir/` serta `native/hostabi/`. Runner dapat dibangun sebagai executable C11 mandiri melalui `make build-native-runner`, lalu memuat, memverifikasi, dan mengeksekusi subset CFIR-1 1.2.0 tanpa menautkan atau menjalankan Go pada fase runtime. Jalur pembuatan artefak compiler tahap-0 dan eksekusi runner native tetap merupakan dua proses/tahap terpisah.

Ini baru lapisan runtime Stage 1, bukan compiler Stage 1. Native Host ABI mencakup 13 operasi host-effectful dan 11 operasi teks, Unicode, dan hash yang dipetakan `bibit/ir_host.un` saat ini; array constructor serta `value.length` ditangani runner. Tes diferensial umum lulus, tetapi edge-case Unicode/quoting belum difuzz menyeluruh. `bibit/compiler.un` belum berhasil dibangun ulang menjadi artefak CFIR-1 yang siap dipakai. Maka Go tetap diperlukan untuk kompilasi Stage 0 dan B28 belum self-hosting. Lihat `native/cfir/README.md` dan `native/hostabi/README.md` untuk kontrak runner dan adapter yang tersedia pada snapshot ini.

## Aturan migrasi

- Sintaks publik tetap mengikuti `docs/SINTAKS.md`.
- Source implementasi baru ditulis dengan VieUnicorn, bukan transliterasi baris-per-baris Go.
- Tidak membuat stub fungsi palsu untuk mempercepat hitungan modul.
- Go hanya boleh dihapus saat gerbang penghapusan pada tahap 8 terpenuhi.
- Fixture source yang menjadi bagian repositori disimpan di `testdata/`; contoh pengguna disimpan di `contoh/`. Laporan eksperimen eksternal dapat disimpan terpisah, tetapi fixture regresi yang dipelihara proyek boleh berada di repositori.

## Gerbang selesai per tahap

Setiap tahap hanya dinyatakan selesai bila implementasi Unicorn dapat menangani korpus fitur tahap itu, menghasilkan keluaran yang sesuai dengan bootstrap sebelumnya, menolak input salah dengan jelas, dan dapat dijalankan dari binary target yang dibangun. Cross-build host tidak sama dengan validasi eksekusi pada perangkat fisik.

## Kontrak parser tahap 2: struktur + Pratt

`ps_analisis(sumber)` menjalankan lexer dan parser struktur Unicorn. Hasil positif adalah jumlah node; `0` berarti sumber ditolak dan penjelasan disimpan pada `ps_galat`. `ps_ast` memiliki tujuh slot per node: jenis pernyataan, indeks token awal, indeks token akhir, kedalaman blok, label, indeks akar ekspresi (atau `-1`), dan metadata tambahan. Untuk node `fungsi`/`bakal`, metadata tambahan menyimpan jumlah parameter; untuk node lain nilainya `-1`.

Parser struktur mengenali blok `jika/lainnya jika/lainnya`, `selama`, `ulang`, `fungsi`, `coba`, `pilih`, `bakal`, dan batas `program/selesai`. Ekspresi untuk deklarasi dasar, `bersama`, penugasan dengan `ubah` maupun bentuk langsung, keluaran, pemanggilan fungsi sebagai pernyataan, pengembalian, kegagalan, kondisi utama `jika`, dan `selama` sudah diurai dan ditautkan ke AST ekspresi. Kondisi `lainnya jika` ikut divalidasi, tetapi belum memiliki node cabang terpisah. Baris `objek` masih direkam mentah tanpa AST properti. Header `ulang`, parameter fungsi, dan sejumlah bentuk pernyataan masih belum menjadi AST semantik lengkap.

`pe_analisis(sumber)` menjalankan Pratt parser mandiri dan menyimpan akar pada `pe_akar`. AST ekspresi memuat node literal, nama, unary, binary, panggilan, larik, indeks, dan anggota. Prioritas aritmetika, perbandingan, logika, dan operator bit diatur sesuai kontrak sintaks. Daftar argumen/elemen memakai tautan agar tidak dibatasi jumlah tetap.

Tahap parser ini masih parsial. Semantic analyzer, IR writer/reader, VM produksi, dan backend masih di Go. Karena VM Go-lah yang menjalankan seed, proyek belum self-hosting.


## Kontrak Semantic Analyzer tahap-2

`sm_analisis()` membaca `ps_ast`, `pe_ast`, dan token header setelah `ps_analisis(sumber)` berhasil. Hasil `1` berarti lolos pemeriksaan tahap ini; `0` berarti ditolak dan diagnostik disimpan dalam `sm_galat`. Pemeriksaan mencakup fungsi ganda/bersarang, deklarasi `bakal`, resolusi nama global dan lokal, parameter, visibility dasar berdasarkan rentang scope, penggunaan sebelum deklarasi, duplikasi simbol pada scope yang sama, assignment ke konstanta, tipe dasar `teks`/`desimal` pada deklarasi/parameter/argumen/assignment/return, operasi aritmetika dasar, jumlah argumen, dan konteks `kembalikan`, `berhenti`, serta `lanjut`.

Belum dicakup: AST cabang `lainnya` yang terpisah, variabel iterasi `ulang`, scope catch `coba`, properti objek, tipe larik/objek lengkap, overload/generik, inferensi tipe penuh, analisis return-path, efek, dan verifikasi impor. `standar.*` masih diterima sebagai namespace tanpa pemeriksaan apakah modulnya sudah diimpor. Karena seed dijalankan VM Go dan compiler produksi masih memakai frontend Go, ini bukan semantic analyzer produksi yang menggantikan Go dan belum membuat proyek self-hosting.


## Bootstrap 17 — verifier VIR-0

Tahap 17 menambahkan pemeriksaan terpisah atas output lowerer. Lulus berarti format stream VIR-0 seed konsisten menurut kontrak B16 dan referensi AST/stack/rentang statement tidak rusak. Ini tidak berarti VIR-0 dapat dieksekusi, tidak membuat basic block, dan tidak menggantikan verifier `.uobj` produksi.


## Bootstrap 18–19 — alur kontrol seed

CFG-0 menyediakan struktur block dan edge untuk `jika`, `lainnya jika`, `lainnya`, `selama`, `ulang`, `berhenti`, dan `lanjut`. CFIR-0 membentuk urutan instruksi dan menyelesaikan target jump berdasarkan indeks instruksi. Ini menutup celah representasi kontrol alur pada pipeline seed, tetapi belum merupakan runtime yang dapat mengeksekusi stream tersebut. Tahap selanjutnya perlu menyusun kontrak bytecode/VM, pemodelan fungsi dan pemanggilan, serta kesesuaian hasil dengan `.uobj` produksi sebelum Go dapat dilepas.


## Gerbang Bootstrap 20–21 — VM seed dan tagged values

VM-0 adalah mesin eksekusi seed, bukan runtime produksi. Ia membaca CFIR-0 yang sudah diverifikasi oleh B19, menjalankan subset opcode secara stack-based, dan membatasi eksekusi hingga satu juta instruksi. Tes VM menguji aritmetika, variabel, kondisi, loop `selama`, output, determinisme, read-only terhadap CFIR, penolakan opcode range yang belum didukung, pembagian nol, dan nama yang tidak tersedia.

Bootstrap 21 sudah memberi tag/payload terpisah untuk empat tipe primitif dan menghubungkannya ke VM. Gerbang berikutnya adalah membangun call-frame dan pemanggilan fungsi, setelah itu memperluas koleksi, objek, iterator, dan builtin. Setelah runtime seed matang, baru kita hubungkan ke artefak `.uobj` produksi. Go tetap diperlukan sampai compiler dan runtime pengganti dibangun oleh VieUnicorn sendiri dan bootstrap berulang cocok pada host target.


## Posisi Bootstrap 24

Bootstrap 23 sudah menghubungkan deklarasi `fungsi` dari source AST ke CFIR-1 B22. Bootstrap 24 memperkuat pemeriksaan semantik sebelum lowering: kesesuaian prototype/definisi, tipe parameter/hasil, argumen bertipe, dan return-path fungsi bertipe. Analisis return-path saat ini mengenali alur berurutan dan semua cabang `jika`/`lainnya jika`/`lainnya`, termasuk `jika` bertingkat; loop tidak dianggap selalu berjalan, sedangkan `coba`/`pilih` masih di luar analisis lengkap.

Suite host B16–B24 lulus 240/240. Tahap ini belum mengganti frontend, semantic analyzer, loader, format `.uobj`, VM produksi, atau backend Go. Batas berikutnya adalah memperluas opcode/ekspresi dan konstruksi bahasa yang dapat diturunkan tanpa membuka celah semantik; setelah itu baru pipeline compiler produksi dapat dimigrasikan. Penghapusan Go tetap menunggu compiler VieUnicorn membangun ulang source compiler-nya sendiri dalam bootstrap berulang yang deterministik dan dapat diverifikasi.

## Posisi terkini setelah B27 dan checkpoint kerja B28

B27 adalah baseline source produksi terbaru pada arsip yang diaudit. Pipeline seed
saat ini mencakup source-function lowering B23, penguatan semantic B24, object
runtime B25, array runtime B26, dan indexed array mutation B27. Go masih menguasai
CLI, production frontend, module loader, `.uobj`, production runtime, serta host
yang menjalankan program seed.

Checkpoint internal B28 menambahkan `bibit/compiler.un` sebagai orchestration
entrypoint Stage 0, `bibit/ir_cfir_artifact.un` sebagai writer/reader artefak
seed `UNICORN26-SEED-CFIR` 1.2.0 (`.ucfir`), dan `bibit/ir_source_loader.un`
untuk ekspansi impor file `.un` relatif, rekursif, deduplikasi, serta pencegahan
siklus. Artefak dapat diverifikasi dan dijalankan dalam proses baru di bawah
host B27. Pengujian membuktikan dua build source identik menghasilkan artefak
byte-identical, impor siklik tidak menggandakan definisi, dan fungsi dapat
merujuk global modul yang dideklarasikan setelah fungsi. Impor native
`#masukan <standar.*>` serta static loader entrypoint masih bergantung pada Go.
Host Call ABI v3 memakai operation ID kanonis, objek `HostCallResult-1`, kode
error stabil, dan capability bitset yang diverifikasi terhadap artefak. Jalur
VM Stage 0 masih memakai adapter Go B27. Checkpoint terpisah Native Host Runtime
v1 kini menyediakan adapter C untuk 13 operasi I/O, filesystem, process args,
dan clock, tetapi belum dihubungkan ke VM. Prototipe native ini baru diuji pada
host Linux x86-64; belum diverifikasi di Termux Android. Stage 1 mandiri dan
self-hosting belum tercapai; bootstrap Stage 0 → Stage 1 → Stage 2 → Stage 3
masih belum lulus. Kontrak runner C dan adapter Host ABI yang benar-benar disertakan pada snapshot
ini dijelaskan di `native/cfir/README.md` dan `native/hostabi/README.md`.
