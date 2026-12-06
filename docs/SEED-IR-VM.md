# VM-0 Seed untuk CFIR-0 — Bootstrap 20

## Tujuan dan posisi

`bibit/ir_vm.un` adalah interpreter stack-based seed yang membaca CFIR-0 dari Bootstrap 19. VM memverifikasi stream sebelum eksekusi, tidak mengubah instruksi CFIR, dan memakai program counter berupa indeks instruksi. Ini belum VM produksi `.uobj`, belum bytecode final, dan belum self-hosting. Source VM ditulis dalam VieUnicorn, tetapi saat ini masih dieksekusi oleh runtime Go bootstrap tahap-0.

## Kontrak masukan

- CFIR-0 harus berhasil dibangun (`ir19_selesai = 1`).
- `ir19_verifikasi()` harus menerima layout block, relocation, target jump, terminator, serta satu `HALT` akhir.
- Record instruksi ber-stride 9: opcode, operand, immediate, source block, target block, target offset, source VIR index, source token, dan metadata stack.
- `JUMP` dan `JUMP_IF_FALSE` menggunakan indeks instruksi CFIR, bukan alamat byte.

## Model nilai Bootstrap 21

Lihat `SEED-IR-VALUE.md`. Tag aktif adalah `KOSONG`, `ANGKA`, `TEKS`, dan `BOOLEAN`. Setiap handle menunjuk slot arena yang menyimpan tag/payload secara paralel. Arithmetic menerima angka; `ADD` membuat teks bila salah satu operand teks; equality bersifat bertipe; AND/OR memakai truthiness. Arena maksimal 65.536 handle dan di-reset tiap run.

## Opcode yang didukung

| Kelompok | Opcode | Perilaku |
|---|---|---|
| Literal/nama | `PUSH_NUMBER`, `PUSH_TEXT`, `PUSH_BOOL`, `LOAD_NAME` | Push nilai atau membaca variabel |
| Unary | `NEGATE`, `BOOL_NOT` | Operasi pada nilai teratas stack |
| Aritmetika | `ADD`, `SUB`, `MUL`, `DIV`, `MOD` | Operasi numerik; pembagian/sisa nol menghasilkan galat |
| Perbandingan | `CMP_GT`, `CMP_LT`, `CMP_EQ`, `CMP_NE`, `CMP_SIMILAR`, `CMP_NEAR`, `CMP_EXACT` | Menghasilkan boolean bertag; tiga opcode terakhir membandingkan properti objek |
| Logika/bit | `AND`, `OR`, `BIT_AND`, `BIT_OR`, `BIT_XOR`, `SHIFT_LEFT`, `SHIFT_RIGHT` | Operasi nilai/bit dasar |
| Variabel | `DECLARE_VAR`, `DECLARE_SHARED`, `DECLARE_CONST`, `DECLARE_TYPED`, `STORE_NAME` | Deklarasi, penyimpanan, dan konstanta |
| Objek | `OBJECT_BEGIN`, `OBJECT_FIELD`, `OBJECT_END`, `DEFINE_OBJECT`, `MEMBER_GET` | Builder objek, simpan/ambil sifat, definisi objek, akses properti |
| Larik/call | `MAKE_ARRAY`, `INDEX_GET`, `INDEX_SET`, `CALL_BUILTIN` Host ABI v3 | Literal, baca/tulis indeks, konstruktor larik, dan dispatch host-call dengan HostCallResult serta capability bitset B28 |
| Call/kontrol/output | `CALL_NAME`, `PRINT`, `POP`, `NOP`, `JUMP`, `JUMP_IF_FALSE`, `RETURN`, `RETURN_VOID`, `HALT` | Output, stack, branch, penghentian |

`DECLARE_TYPED` menerima tipe `teks` dan `desimal` untuk nilai yang sudah tersedia. Literal angka yang diterima saat ini adalah integer kanonis; `teks_ke_angka` tahap bootstrap belum mem-parsing literal pecahan.

## Penolakan eksplisit

Preflight memeriksa semua opcode sebelum instruksi pertama dijalankan. Karena itu program yang berisi fitur belum didukung tidak akan menjalankan sebagian efek samping lalu gagal di tengah. Opcode/fasilitas yang belum didukung mencakup `MAKE_RANGE`, `ITER_NEXT`, `CALL_VALUE`, penugasan properti, `THROW`, dan exception. Bootstrap 25 mengaktifkan konstruksi/access objek dasar dan operator `CMP_SIMILAR`, `CMP_NEAR`, `CMP_EXACT`; Bootstrap 26 mengaktifkan `MAKE_ARRAY`, `INDEX_GET`, serta builtin `larik`/`larik_desimal`; Bootstrap 27 mengaktifkan `INDEX_SET` untuk assignment elemen larik; checkpoint internal B28 menambahkan allowlist `CALL_BUILTIN` Host Call ABI v3 dengan operation ID kanonis, hasil HostCallResult, dan capability bitset untuk teks, hash, file, argumen proses, dan waktu. Adapter masih memanggil layanan host Go B27, bukan native host yang mandiri. Detailnya dijelaskan pada `SEED-IR-OBJECT.md` dan `SEED-IR-ARRAY.md`. Function Runtime B22 menambahkan `CALL_NAME` melalui modul `ir_function.un`; lihat `SEED-IR-FUNCTION.md`. Builtin di luar allowlist Host ABI v3, `CALL_VALUE`, iterator `ulang`, exception, GC, dan VM produksi tetap belum didukung.

## Keamanan runtime

- Stack dan tabel variabel dialokasikan berdasarkan ukuran stream/AST dengan batas minimum.
- Pembacaan nama yang belum dideklarasikan ditolak.
- Deklarasi ganda ditolak; konstanta tidak dapat ditulis ulang.
- Target jump dan HALT diverifikasi sebelum eksekusi.
- Batas langkah default adalah 1.000.000 instruksi untuk menghindari loop tak berujung.
- Pembagian nol, stack underflow/overflow, dan program counter di luar stream menghasilkan diagnostik.
- `ir19_instructions` dibaca saja; pengujian membandingkan snapshot sebelum dan sesudah eksekusi.

## Pengujian

`pengujian-unicorn26-bootstrap.20/ir-vm-tests.un` menguji VM-0 dengan 27 pemeriksaan. `pengujian-unicorn26-bootstrap.21/ir-value-tests.un` menguji tagged value dan integrasi VM dengan 46 pemeriksaan. Regresi B16–B20 berjumlah 118/118; total B16–B21 164/164 lulus pada host B21. B22 mengaktifkan `CALL_NAME` dan call-frame melalui modul Function Runtime; B23 menghubungkan fungsi source-level, B24 menguatkan kontrak semantik fungsi, B25 mengaktifkan objek runtime dasar, B26 menambahkan larik serta akses indeks, dan B27 menambahkan penulisan indeks. Suite B25 24/24 dan total B16–B25 264/264 lulus pada host B25. Suite B26 terpisah berisi 28 pemeriksaan. B27 menambah suite 22 pemeriksaan untuk mutasi larik; pada validasi host B27, regresi B16–B26 lulus 292/292 dan total B16–B27 lulus 314/314. Pengujian Android/Termux untuk tiap rilis tetap harus dilakukan setelah pemasangan binary terkait.

## Batas self-hosting

VM-0 tidak menggantikan `internal/runtime` Go. `unicorn26 run <berkas.un>` tetap menggunakan parser/runtime Go produksi dan `.uobj` tetap format IR produksi Go. B20–B27 membuktikan jalur VM seed, tagged value, call-frame, fungsi source-level, objek runtime dasar, serta baca/tulis larik pada CFIR-1 tertulis dalam VieUnicorn dan dapat diuji melalui interpreter bootstrap. Penghapusan Go menunggu frontend produksi, format artefak, VM penuh, pustaka, backend, dan bootstrap berulang memiliki pengganti yang tervalidasi.
