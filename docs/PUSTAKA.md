# Pustaka VieUnicorn 26

Pencipta dan pengembang: **Rasya**. Katalog mempertahankan nama modul dan API yang tercatat pada referensi VieUnicorn. File `.un` modul ditulis ulang sebagai deklarasi metadata; implementasi native baru masih bertahap. Modul yang belum porting ditolak saat `#masukan` agar tidak berpura-pura tersedia.

| Ruang nama | Modul | Status | Fungsi terdata |
|---|---|---|---|
| `standar` | [`acak`](../pustaka/standar/acak.un) | Terdata, belum diporting | acak_antara, koin, dadu |
| `standar` | [`acakaman`](../pustaka/standar/acakaman.un) | Terdata, belum diporting | __acak_kernel, acak_aman_antara, __token_acak, token_acak |
| `standar` | [`acakumum`](../pustaka/standar/acakumum.un) | Terdata, belum diporting | acak_benih, acak_lanjut, acak_dalam |
| `standar` | [`alamat`](../pustaka/standar/alamat.un) | Terdata, belum diporting | __al_potong, __titik_dua, __tuan_alamat, port_alamat_teks, tuan_alamat |
| `standar` | [`alamatlayanan`](../pustaka/standar/alamatlayanan.un) | Terdata, belum diporting | __sama_layanan, port_layanan, nama_layanan |
| `standar` | [`algoritma`](../pustaka/standar/algoritma.un) | Terdata, belum diporting | adalah_prima, prima_berikutnya, hitung_prima, pangkat_modulo |
| `standar` | [`aliran`](../pustaka/standar/aliran.un) | Terdata, belum diporting | aliran_buka, aliran_byte, aliran_lompat, aliran_tutup |
| `standar` | [`aljabar`](../pustaka/standar/aljabar.un) | Runtime parsial | selesaikan_linear, diskriminan, nilai_polinom |
| `standar` | [`animasi`](../pustaka/standar/animasi.un) | Terdata, belum diporting | muncul, geser_naik, denyut |
| `standar` | [`antrean`](../pustaka/standar/antrean.un) | Runtime parsial | antrean_baru, panjang_antrean, masuk_antrean, keluar_antrean |
| `standar` | [`antrianprioritas`](../pustaka/standar/antrianprioritas.un) | Terdata, belum diporting | antriprio_baru, antriprio_masuk, antriprio_keluar, antriprio_banyak |
| `standar` | [`arahteks`](../pustaka/standar/arahteks.un) | Terdata, belum diporting | kanan_ke_kiri |
| `standar` | [`argon`](../pustaka/standar/argon.un) | Terdata, belum diporting | __ag_urutan, __ag_awal, __ag_putar, __ag_g, blake2b_ke, __ag_le32, __ag_tempel, __ag_panjang, __ag_campur, __ag_aduk … (+3) |
| `standar` | [`argumen`](../pustaka/standar/argumen.un) | Runtime parsial | __baca_argumen, jumlah_argumen, __argumen_ke, argumen_ke |
| `standar` | [`aritmetika`](../pustaka/standar/aritmetika.un) | Runtime parsial | sisa_bagi, pangkat, faktorial, fpb, kpk |
| `standar` | [`arsip`](../pustaka/standar/arsip.un) | Terdata, belum diporting | __ars_angka, arsip_tambah, __ars_baca, arsip_banyak, arsip_ada, arsip_ambil |
| `standar` | [`asinkron`](../pustaka/standar/asinkron.un) | Terdata, belum diporting | asinkron_mulai, asinkron_selesai, asinkron_tunggu, asinkron_dua, asinkron_rantai_dalam, asinkron_rantai |
| `standar` | [`atomik`](../pustaka/standar/atomik.un) | Terdata, belum diporting | atomik_baru, atomik_baca, atomik_tambah, atomik_tukar, atomik_ganti_kalau, atomik_buang |
| `standar` | [`atribut`](../pustaka/standar/atribut.un) | Terdata, belum diporting | atribut_baru, __atribut_cari, atribut_pasang, atribut_ada, atribut_ambil |
| `standar` | [`autentikasi`](../pustaka/standar/autentikasi.un) | Terdata, belum diporting | __b64, __kepala_dasar, kepala_dasar |
| `standar` | [`bagianbanyak`](../pustaka/standar/bagianbanyak.un) | Terdata, belum diporting | __garis_batas, jumlah_bagian_multi, __badan_multi, __kosong_di, badan_multi |
| `standar` | [`bahasa`](../pustaka/standar/bahasa.un) | Runtime parsial | __kata_bilang, __satuan, __bilang, __terbilang, terbilang, sapaan |
| `standar` | [`basisdata`](../pustaka/standar/basisdata.un) | Terdata, belum diporting | bd_buka, __bd_letak, bd_simpan, bd_ambil, bd_banyak, bd_tutup |
| `standar` | [`berkas`](../pustaka/standar/berkas.un) | Runtime parsial | __isi_berkas, baca_berkas, __simpan, tulis_berkas, tambah_berkas, ukuran_berkas, hapus_berkas |
| `standar` | [`berkassementara`](../pustaka/standar/berkassementara.un) | Terdata, belum diporting | __tambah_angka, __nama_sementara, nama_sementara |
| `standar` | [`bilangan`](../pustaka/standar/bilangan.un) | Runtime parsial | genap, ganjil, tanda_angka, habis_dibagi |
| `standar` | [`bilanganbesar`](../pustaka/standar/bilanganbesar.un) | Terdata, belum diporting | __raksasa_tambah, __buang_nol, __raksasa_kali, raksasa_banding, raksasa_tambah, raksasa_kali |
| `standar` | [`bilanganinterval`](../pustaka/standar/bilanganinterval.un) | Terdata, belum diporting | selang_baru, selang_berisi, selang_tumpang, selang_panjang, selang_tambah, selang_bawah, selang_atas |
| `standar` | [`bit`](../pustaka/standar/bit.un) | Runtime parsial | geser_kiri, geser_kanan, bit_ke, __gabung_bit, bit_dan, bit_atau, bit_beda, hitung_bit_satu |
| `standar` | [`byte`](../pustaka/standar/byte.un) | Terdata, belum diporting | byte_baru, byte_banyak, byte_isi, byte_ambil, byte_jumlah |
| `standar` | [`csv`](../pustaka/standar/csv.un) | Terdata, belum diporting | jumlah_kolom, __kolom_csv, kolom_csv |
| `standar` | [`daftar`](../pustaka/standar/daftar.un) | Terdata, belum diporting | daftar_baru, daftar_banyak, daftar_tambah, daftar_ambil, daftar_ubah, daftar_buang |
| `standar` | [`dekompresi`](../pustaka/standar/dekompresi.un) | Terdata, belum diporting | buat_delta, buka_delta |
| `standar` | [`dekripsi`](../pustaka/standar/dekripsi.un) | Terdata, belum diporting | dekripsi_chacha |
| `standar` | [`deserialisasi`](../pustaka/standar/deserialisasi.un) | Terdata, belum diporting | __bidang, bidang_ada, bidang_teks |
| `standar` | [`desimal`](../pustaka/standar/desimal.un) | Terdata, belum diporting | desimal_dari_teks, desimal_kali, desimal_bagi, __d_angka, __desimal_teks, desimal_teks |
| `standar` | [`diagnostik`](../pustaka/standar/diagnostik.un) | Terdata, belum diporting | nomor_proses_ini, memori_dipakai_kb, berkas_terbuka_sah |
| `standar` | [`direktori`](../pustaka/standar/direktori.un) | Runtime parsial | buat_direktori, hapus_direktori, pindah_direktori |
| `standar` | [`dns`](../pustaka/standar/dns.un) | Terdata, belum diporting | susun_kueri_dns, __di_hosts, cari_di_hosts |
| `standar` | [`durasi`](../pustaka/standar/durasi.un) | Terdata, belum diporting | durasi_jam, durasi_menit, durasi_detik, __dua_durasi, __durasi_teks, durasi_teks |
| `standar` | [`efek`](../pustaka/standar/efek.un) | Terdata, belum diporting | blur, glow, bayangan, transparan |
| `standar` | [`ekspresireguler`](../pustaka/standar/ekspresireguler.un) | Terdata, belum diporting | __re_di, cocok_regex |
| `standar` | [`enkripsi`](../pustaka/standar/enkripsi.un) | Terdata, belum diporting | __cc_putar, __cc_seperempat, __cc_kata, enkripsi_chacha |
| `standar` | [`formatbiner`](../pustaka/standar/formatbiner.un) | Terdata, belum diporting | tulis_varint, baca_varint |
| `standar` | [`formatteks`](../pustaka/standar/formatteks.un) | Runtime parsial | __rata, __rata_kanan, __rata_kiri, __ulang_teks, __ribuan, rata_kanan, rata_kiri, ulang_teks, ribuan |
| `standar` | [`formatwaktu`](../pustaka/standar/formatwaktu.un) | Terdata, belum diporting | nama_hari, nama_bulan, __format_jam, format_jam |
| `standar` | [`fungsi`](../pustaka/standar/fungsi.un) | Terdata, belum diporting | petakan_dengan, saring, lipat_dengan, letak_yang, hitung_yang, ulang_terapkan, sambung_fungsi |
| `standar` | [`gaya`](../pustaka/standar/gaya.un) | Terdata, belum diporting | warna, latar, ukuran_huruf, jarak, tengah |
| `standar` | [`geometri`](../pustaka/standar/geometri.un) | Runtime parsial | luas_persegi_panjang, keliling_persegi_panjang, luas_segitiga, luas_lingkaran, keliling_lingkaran, jarak_kuadrat |
| `standar` | [`graf`](../pustaka/standar/graf.un) | Terdata, belum diporting | graf_baru, graf_sambung, graf_tersambung, graf_derajat, graf_jarak |
| `standar` | [`grafis`](../pustaka/standar/grafis.un) | Terdata, belum diporting | kanvas_baru, bersihkan_kanvas, titik_kanvas, garis_kanvas, kotak_kanvas, tampilkan_kanvas |
| `standar` | [`hash`](../pustaka/standar/hash.un) | Runtime parsial | hash_djb2, hash_adler32 |
| `standar` | [`hasil`](../pustaka/standar/hasil.un) | Terdata, belum diporting | __hasil_buat, hasil_sukses, hasil_gagal, hasil_berhasil, hasil_nilai, hasil_kode |
| `standar` | [`hasiltertunda`](../pustaka/standar/hasiltertunda.un) | Terdata, belum diporting | tunda_baru, tunda_ambil, tunda_sudah, tunda_buang |
| `standar` | [`himpunan`](../pustaka/standar/himpunan.un) | Terdata, belum diporting | himpunan_baru, __letak_himpunan, ada_di_himpunan, isi_ke_himpunan, buang_dari_himpunan, besar_himpunan |
| `standar` | [`hkdf`](../pustaka/standar/hkdf.un) | Terdata, belum diporting | hkdf_ke |
| `standar` | [`hmac`](../pustaka/standar/hmac.un) | Terdata, belum diporting | __s256_putar, __s256_tetap, __s256_byte, __s256, sha256_ke, hmac_ke, __hx, __heksa_byte, __sha256_heksa, __hmac_heksa … (+3) |
| `standar` | [`html`](../pustaka/standar/html.un) | Terdata, belum diporting | judul, subjudul, paragraf, kartu, tautan, tombol, gambar, halaman |
| `standar` | [`http`](../pustaka/standar/http.un) | Terdata, belum diporting | __h_tempel, __h_baris, __permintaan_get, __badan_jawaban, permintaan_get, badan_jawaban |
| `standar` | [`identitas`](../pustaka/standar/identitas.un) | Terdata, belum diporting | __uuid, uuid_baru |
| `standar` | [`indeks`](../pustaka/standar/indeks.un) | Terdata, belum diporting | indeks_baru, indeks_tambah, indeks_posisi, indeks_ambil |
| `standar` | [`ip`](../pustaka/standar/ip.un) | Terdata, belum diporting | __blok_ip, ip_awal, ip_siaran, ip_dalam_jaringan, ip_dari |
| `standar` | [`ipv4`](../pustaka/standar/ipv4.un) | Terdata, belum diporting | ipv4_ke_angka, ipv4_pribadi, __tulis_ip, __angka_ke_ipv4, angka_ke_ipv4 |
| `standar` | [`ipv6`](../pustaka/standar/ipv6.un) | Terdata, belum diporting | __nilai_v6, __urai_v6, ipv6_sah, ipv6_kelompok |
| `standar` | [`izin`](../pustaka/standar/izin.un) | Terdata, belum diporting | atur_izin, baca_izin |
| `standar` | [`jalur`](../pustaka/standar/jalur.un) | Terdata, belum diporting | __garis_akhir, __ambil_jalur, __nama_dari_jalur, __induk_jalur, __akhiran_jalur, __gabung_jalur, nama_dari_jalur, induk_jalur, akhiran_jalur, gabung_jalur |
| `standar` | [`jammonoton`](../pustaka/standar/jammonoton.un) | Terdata, belum diporting | monoton_milidetik, selisih_milidetik |
| `standar` | [`janji`](../pustaka/standar/janji.un) | Terdata, belum diporting | janji_baru, janji_penuhi, janji_sudah, janji_tunggu, janji_buang |
| `standar` | [`jaringan`](../pustaka/standar/jaringan.un) | Terdata, belum diporting | __lepas, __alamat, __dengar, dengar, dengar_semua, terima, __sambung, sambung, __terima_isi, baca_koneksi … (+8) |
| `standar` | [`jejak`](../pustaka/standar/jejak.un) | Terdata, belum diporting | jejak_angka |
| `standar` | [`json`](../pustaka/standar/json.un) | Terdata, belum diporting | __letak_json, json_ada, json_angka, __json_teks, json_teks |
| `standar` | [`kalender`](../pustaka/standar/kalender.un) | Terdata, belum diporting | kabisat, hari_dalam_bulan, hari_ke |
| `standar` | [`kamus`](../pustaka/standar/kamus.un) | Terdata, belum diporting | kamus_baru, __kamus_cari, kamus_pasang, kamus_ada, kamus_ambil, kamus_banyak |
| `standar` | [`kanal`](../pustaka/standar/kanal.un) | Terdata, belum diporting | kanal_baru, kanal_kabari_dalam, kanal_kirim, kanal_terima, kanal_tutup, kanal_isi, kanal_buang |
| `standar` | [`kantor`](../pustaka/standar/kantor.un) | Terdata, belum diporting | kb_tambah, kb_kurang, kb_kali, kb_bagi, kb_dari_bulat, kb_ke_bulat, kb_pecahan, kb_kurang_dari, kb_mutlak, kantor_aktif … (+8) |
| `standar` | [`karakter`](../pustaka/standar/karakter.un) | Terdata, belum diporting | kode_di, adalah_angka, adalah_huruf, adalah_spasi, __ganti_kotak, __huruf_besar, __huruf_kecil, huruf_besar, huruf_kecil |
| `standar` | [`kelompoktugas`](../pustaka/standar/kelompoktugas.un) | Terdata, belum diporting | grup_baru, grup_tambah, grup_banyak, grup_tunggu, grup_buang |
| `standar` | [`kepala`](../pustaka/standar/kepala.un) | Terdata, belum diporting | __kecil_kepala, __ambil_kepala, ambil_kepala |
| `standar` | [`kepemilikan`](../pustaka/standar/kepemilikan.un) | Terdata, belum diporting | milik_baru, pinjam_baca, pinjam_ubah, lepas_baca, lepas_ubah |
| `standar` | [`kesalahan`](../pustaka/standar/kesalahan.un) | Terdata, belum diporting | galat_baru, galat_kode, __salin_galat, __panjang_galat, galat_pesan |
| `standar` | [`keselarasan`](../pustaka/standar/keselarasan.un) | Terdata, belum diporting | sejajar_turun, sejajar_naik, sisa_ke_kelipatan |
| `standar` | [`keteranganberkas`](../pustaka/standar/keteranganberkas.un) | Terdata, belum diporting | __keterangan, ukuran_dari, waktu_ubah, __jenis_jalur, adalah_direktori, adalah_berkas_biasa |
| `standar` | [`kolasi`](../pustaka/standar/kolasi.un) | Terdata, belum diporting | __kecil_kolasi, urut_tanpa_kotak, sama_tanpa_kotak |
| `standar` | [`koleksi`](../pustaka/standar/koleksi.un) | Terdata, belum diporting | __ada_di, unik, irisan, gabungan |
| `standar` | [`kompleks`](../pustaka/standar/kompleks.un) | Terdata, belum diporting | kompleks_baru, bagian_nyata, bagian_khayal, kompleks_tambah, kompleks_kali, modulus_kuadrat |
| `standar` | [`kompresi`](../pustaka/standar/kompresi.un) | Terdata, belum diporting | __kompres_rle, __olah_rle, __buka_rle, kompres_rle, buka_rle |
| `standar` | [`konfigurasi`](../pustaka/standar/konfigurasi.un) | Terdata, belum diporting | __konfigurasi_ambil, konfigurasi_ambil |
| `standar` | [`konkurensi`](../pustaka/standar/konkurensi.un) | Terdata, belum diporting | konkurensi_inti, petakan_barengan |
| `standar` | [`konstanta`](../pustaka/standar/konstanta.un) | Terdata, belum diporting | detik_per_hari, byte_per_kb, angka_terbesar, pi_ribuan, e_ribuan |
| `standar` | [`konversi`](../pustaka/standar/konversi.un) | Terdata, belum diporting | __ke_basis, __dari_basis, biner_ke_angka, heksa_ke_angka, angka_ke_biner, angka_ke_oktal, angka_ke_heksa, __romawi_isi, __romawi, angka_ke_romawi |
| `standar` | [`konversisatuan`](../pustaka/standar/konversisatuan.un) | Terdata, belum diporting | celsius_ke_fahrenheit, fahrenheit_ke_celsius, km_ke_meter, meter_ke_cm, jam_ke_detik, kb_ke_byte, mb_ke_byte |
| `standar` | [`kripto`](../pustaka/standar/kripto.un) | Terdata, belum diporting | __kr_tanda, segel, buka_segel |
| `standar` | [`kuki`](../pustaka/standar/kuki.un) | Terdata, belum diporting | __ambil_kuki_dari, ambil_kuki_dari |
| `standar` | [`kunci`](../pustaka/standar/kunci.un) | Terdata, belum diporting | kunci_acak |
| `standar` | [`kuncitimbal`](../pustaka/standar/kuncitimbal.un) | Terdata, belum diporting | timbal_baru, timbal_tukar_dalam, timbal_ambil, timbal_coba, timbal_lepas, timbal_buang |
| `standar` | [`kursor`](../pustaka/standar/kursor.un) | Terdata, belum diporting | kursor_baru, kursor_posisi, kursor_ke, kursor_maju, kursor_mundur, kursor_nilai |
| `standar` | [`kurva`](../pustaka/standar/kurva.un) | Terdata, belum diporting | __kv_gf, __kv_buang, __kv_salin, __kv_tambah, __kv_kurang, __kv_bawa, __kv_tukar, __kv_kemas, __kv_urai, __kv_kali … (+4) |
| `standar` | [`larik`](../pustaka/standar/larik.un) | Runtime parsial | isi_larik, salin_larik, larik_sama, tukar_larik |
| `standar` | [`layar`](../pustaka/standar/layar.un) | Runtime parsial | tulis, tulis_angka, baris_baru, baca_angka, baca_baris |
| `standar` | [`lingkungan`](../pustaka/standar/lingkungan.un) | Runtime parsial | __cari_lingkungan, ada_lingkungan, baca_lingkungan |
| `standar` | [`linux`](../pustaka/standar/linux.un) | Terdata, belum diporting | __isi, __tulis_isi, __ada, __hapus, baca_file, tulis_file, tambah_file, ada_file, hapus_file |
| `standar` | [`lokal`](../pustaka/standar/lokal.un) | Terdata, belum diporting | __rupiah, rupiah |
| `standar` | [`matematika`](../pustaka/standar/matematika.un) | Terdata, belum diporting | mutlak, terkecil, terbesar, akar, sinus, kosinus, acak |
| `standar` | [`matriks`](../pustaka/standar/matriks.un) | Terdata, belum diporting | matriks_baru, matriks_isi, matriks_ambil, matriks_tambah, matriks_kali |
| `standar` | [`matriksangka`](../pustaka/standar/matriksangka.un) | Terdata, belum diporting | transpos, matriks_satuan, jejak_matriks, determinan2, __m3, determinan3 |
| `standar` | [`memori`](../pustaka/standar/memori.un) | Terdata, belum diporting | pesan, bebas |
| `standar` | [`mengambang`](../pustaka/standar/mengambang.un) | Runtime parsial | des_mutlak, des_akar, des_eksp, des_ln, des_sin, des_cos, des_tanh, des_sigmoid |
| `standar` | [`metadata`](../pustaka/standar/metadata.un) | Terdata, belum diporting | metadata_baru, metadata_letak_dalam, metadata_pasang, metadata_ada, metadata_ambil, metadata_hapus, metadata_banyak, metadata_buang |
| `standar` | [`migrasi`](../pustaka/standar/migrasi.un) | Terdata, belum diporting | versi_skema, naikkan_skema |
| `standar` | [`nilai`](../pustaka/standar/nilai.un) | Terdata, belum diporting | tukar_nilai, salin_nilai, nilai_sama, pindah_nilai |
| `standar` | [`nilailokalperutas`](../pustaka/standar/nilailokalperutas.un) | Terdata, belum diporting | lokal_baru, lokal_cari_dalam, lokal_pasang, lokal_ambil, lokal_lepas, lokal_buang |
| `standar` | [`normalisasi`](../pustaka/standar/normalisasi.un) | Terdata, belum diporting | __rapatkan_spasi, rapatkan_spasi |
| `standar` | [`numerik`](../pustaka/standar/numerik.un) | Terdata, belum diporting | akar_kubik, log_dua, banyak_digit, jumlah_digit, balik_angka |
| `standar` | [`operator`](../pustaka/standar/operator.un) | Terdata, belum diporting | terapkan_operator, lipat |
| `standar` | [`opsional`](../pustaka/standar/opsional.un) | Terdata, belum diporting | opsi_isi, opsi_kosong, opsi_ada, opsi_atau |
| `standar` | [`optimasi`](../pustaka/standar/optimasi.un) | Terdata, belum diporting | ransel |
| `standar` | [`otorisasi`](../pustaka/standar/otorisasi.un) | Terdata, belum diporting | punya_hak, beri_hak, cabut_hak |
| `standar` | [`pasangan`](../pustaka/standar/pasangan.un) | Terdata, belum diporting | pasangan_baru, pasangan_kiri, pasangan_kanan |
| `standar` | [`pbkdf`](../pustaka/standar/pbkdf.un) | Terdata, belum diporting | pbkdf2_ke |
| `standar` | [`pecahan`](../pustaka/standar/pecahan.un) | Terdata, belum diporting | __fpb_pecahan, pecahan_baru, pembilang, penyebut, pecahan_tambah, pecahan_kurang, pecahan_kali, pecahan_bagi |
| `standar` | [`pecahanangka`](../pustaka/standar/pecahanangka.un) | Terdata, belum diporting | __fpb_angka, sederhana_atas, sederhana_bawah, banding_pecahan |
| `standar` | [`pekerja`](../pustaka/standar/pekerja.un) | Terdata, belum diporting | pekerja_putar_dalam, pekerja_baru, pekerja_kasih, pekerja_sudah, pekerja_selesai |
| `standar` | [`pemanggilbalik`](../pustaka/standar/pemanggilbalik.un) | Terdata, belum diporting | balik_baru, balik_daftar, balik_picu, balik_lepas |
| `standar` | [`pembaca`](../pustaka/standar/pembaca.un) | Terdata, belum diporting | jumlah_kata, __kata_ke, jumlah_baris, kata_ke |
| `standar` | [`pembentukteks`](../pustaka/standar/pembentukteks.un) | Terdata, belum diporting | __b_angka, __bentuk, bentuk_angka |
| `standar` | [`pemecahan`](../pustaka/standar/pemecahan.un) | Terdata, belum diporting | __pisah_cocok, banyak_pecahan, __pecahan_ke, pecahan_ke |
| `standar` | [`pemeriksadata`](../pustaka/standar/pemeriksadata.un) | Terdata, belum diporting | sah_angka, sah_surel, sah_luhn |
| `standar` | [`pemetaan`](../pustaka/standar/pemetaan.un) | Terdata, belum diporting | __olah_tiap, tiap_tambah, tiap_kali, tiap_kuadrat, tiap_mutlak |
| `standar` | [`pemetaanberkas`](../pustaka/standar/pemetaanberkas.un) | Terdata, belum diporting | lihat_ukuran, lihat_berkas, lihat_byte, lihat_tutup |
| `standar` | [`pemisahteks`](../pustaka/standar/pemisahteks.un) | Terdata, belum diporting | jumlah_bagian, __bagian_ke, __pangkas_spasi, bagian_ke, pangkas_spasi |
| `standar` | [`pencarian`](../pustaka/standar/pencarian.un) | Terdata, belum diporting | cari_angka, cari_biner |
| `standar` | [`pencatatan`](../pustaka/standar/pencatatan.un) | Terdata, belum diporting | __catat, catat_info, catat_awas, catat_salah |
| `standar` | [`penegasan`](../pustaka/standar/penegasan.un) | Terdata, belum diporting | tegaskan, tegaskan_sama |
| `standar` | [`pengamatan`](../pustaka/standar/pengamatan.un) | Terdata, belum diporting | amati_baru, amati, amatan, amatan_total |
| `standar` | [`pengecualian`](../pustaka/standar/pengecualian.un) | Terdata, belum diporting | pastikan, jalankan_aman |
| `standar` | [`pengelompokan`](../pustaka/standar/pengelompokan.un) | Terdata, belum diporting | hitung_sama, hitung_dalam, kelompok_sisa |
| `standar` | [`penggabungan`](../pustaka/standar/penggabungan.un) | Terdata, belum diporting | __tempel, __gabung_teks, __gabung_angka, gabung_teks, gabung_angka |
| `standar` | [`penghalang`](../pustaka/standar/penghalang.un) | Terdata, belum diporting | penghalang_baru, penghalang_tunggu, penghalang_putaran, penghalang_buang |
| `standar` | [`penghentian`](../pustaka/standar/penghentian.un) | Terdata, belum diporting | berhenti, berhenti_dengan_pesan |
| `standar` | [`penghitungwaktu`](../pustaka/standar/penghitungwaktu.un) | Terdata, belum diporting | __kini_ms, hitung_mulai, hitung_lama, hitung_ulang |
| `standar` | [`pengingat`](../pustaka/standar/pengingat.un) | Terdata, belum diporting | pengingat_baru, pengingat_tambah, pengingat_banyak, __ingat_ambil, pengingat_ambil |
| `standar` | [`pengodean`](../pustaka/standar/pengodean.un) | Terdata, belum diporting | __angka_heksa, __nilai_angka_heksa, __ke_heksa, __dari_heksa, __huruf64, __ke_basis64, ke_heksa, dari_heksa, ke_basis64 |
| `standar` | [`pengujian`](../pustaka/standar/pengujian.un) | Terdata, belum diporting | uji_baru, uji_sama, uji_lulus, uji_gagal |
| `standar` | [`pengukuran`](../pustaka/standar/pengukuran.un) | Terdata, belum diporting | selisih_mutlak, dalam_toleransi, galat_persen |
| `standar` | [`pengulang`](../pustaka/standar/pengulang.un) | Terdata, belum diporting | ulang_baru, ulang_ada, ulang_ambil, ulang_awal |
| `standar` | [`penguncianberkas`](../pustaka/standar/penguncianberkas.un) | Terdata, belum diporting | ambil_kunci, lepas_kunci |
| `standar` | [`pengurai`](../pustaka/standar/pengurai.un) | Terdata, belum diporting | __u_lihat, __u_maju, __u_faktor, __u_kali, __u_jumlah, __u_jalankan, hitung_ungkapan, ungkapan_sah |
| `standar` | [`penguraianwaktu`](../pustaka/standar/penguraianwaktu.un) | Terdata, belum diporting | __angka_tetap, uraikan_jam, uraikan_tanggal |
| `standar` | [`pengurutan`](../pustaka/standar/pengurutan.un) | Terdata, belum diporting | urutkan, balik_urutan |
| `standar` | [`penjadwal`](../pustaka/standar/penjadwal.un) | Terdata, belum diporting | jadwal_baru, jadwal_tambah, jadwal_banyak, jadwal_ambil |
| `standar` | [`penulis`](../pustaka/standar/penulis.un) | Terdata, belum diporting | tulis_buka, tulis_baris, tulis_tutup |
| `standar` | [`penunjuk`](../pustaka/standar/penunjuk.un) | Terdata, belum diporting | baca_penunjuk, tulis_penunjuk, geser_penunjuk, penunjuk_kosong |
| `standar` | [`penutupan`](../pustaka/standar/penutupan.un) | Terdata, belum diporting | tutupan_baru, tutupan_panggil, tutupan_panggil2, tutupan_bekal, tutupan_ganti_bekal, tutupan_buang |
| `standar` | [`penyangga`](../pustaka/standar/penyangga.un) | Terdata, belum diporting | penyangga_baru, panjang_penyangga, __penyangga_byte, penyangga_tambah, penyangga_tambah_angka, __penyangga_teks, penyangga_teks |
| `standar` | [`penyaring`](../pustaka/standar/penyaring.un) | Terdata, belum diporting | __saring, saring_genap, saring_lebih, saring_kurang, saring_buang |
| `standar` | [`penyimpananjarang`](../pustaka/standar/penyimpananjarang.un) | Terdata, belum diporting | jarang_baru, __letak_jarang, jarang_isi, jarang_ambil, jarang_banyak |
| `standar` | [`penyusur`](../pustaka/standar/penyusur.un) | Terdata, belum diporting | susur_baru, susur_lihat, susur_habis, susur_maju, susur_lewati_spasi, susur_angka |
| `standar` | [`perantara`](../pustaka/standar/perantara.un) | Terdata, belum diporting | __pr_tempel, __susun_connect, kode_perantara, susun_connect |
| `standar` | [`perbandingan`](../pustaka/standar/perbandingan.un) | Terdata, belum diporting | bandingkan_angka, bandingkan_teks, diawali, diakhiri |
| `standar` | [`permintaan`](../pustaka/standar/permintaan.un) | Terdata, belum diporting | __kata_permintaan, __metode_permintaan, __jalur_permintaan, __kueri_permintaan, metode_permintaan, jalur_permintaan, kueri_permintaan |
| `standar` | [`perubahanberkas`](../pustaka/standar/perubahanberkas.un) | Terdata, belum diporting | __potret, pantau_berkas, berkas_berubah |
| `standar` | [`perusahaan`](../pustaka/standar/perusahaan.un) | Terdata, belum diporting | pf_n, pf_jumlah_nilai, pf_jumlah_bobot, pf_w, pf_v, pf_mutlak, pf_eksp, pf_ekstra, pf_mode, pf_aktif … (+15) |
| `standar` | [`pesan`](../pustaka/standar/pesan.un) | Terdata, belum diporting | pesan_baru, pesan_jenis, pesan_dari, pesan_isi, pesan_buang |
| `standar` | [`peta`](../pustaka/standar/peta.un) | Runtime parsial | peta_baru, __letak_peta, peta_isi, peta_ambil, peta_ada, peta_hapus, peta_banyak |
| `standar` | [`pohon`](../pustaka/standar/pohon.un) | Terdata, belum diporting | pohon_baru, pohon_banyak, pohon_isi, pohon_ada, __pohon_ujung, pohon_terkecil, pohon_terbesar, __pohon_telusur, pohon_urut |
| `standar` | [`pola`](../pustaka/standar/pola.un) | Runtime parsial | cocok_pola |
| `standar` | [`presisi`](../pustaka/standar/presisi.un) | Terdata, belum diporting | bagi_terdekat, bagi_ke_atas, bagi_ke_bawah, persen_dari |
| `standar` | [`probabilitas`](../pustaka/standar/probabilitas.un) | Terdata, belum diporting | permutasi, kombinasi, peluang_persen |
| `standar` | [`profil`](../pustaka/standar/profil.un) | Terdata, belum diporting | __mikro, profil_baru, profil_mulai, profil_selesai, profil_hitungan, profil_mikrodetik |
| `standar` | [`rahasia`](../pustaka/standar/rahasia.un) | Terdata, belum diporting | sama_rahasia, hapus_rahasia |
| `standar` | [`referensi`](../pustaka/standar/referensi.un) | Terdata, belum diporting | referensi_baru, referensi_ambil, referensi_taruh, referensi_lepas |
| `standar` | [`refleksi`](../pustaka/standar/refleksi.un) | Terdata, belum diporting | refleksi_jumlah_isian, refleksi_bisa_dipanggil, refleksi_panggil, refleksi_panjang_larik |
| `standar` | [`rentang`](../pustaka/standar/rentang.un) | Terdata, belum diporting | dalam_rentang, jepit, skala |
| `standar` | [`rentangiterasi`](../pustaka/standar/rentangiterasi.un) | Terdata, belum diporting | rentang_baru, rentang_ada, rentang_ambil |
| `standar` | [`respons`](../pustaka/standar/respons.un) | Terdata, belum diporting | __r_teks, __r_angka, __r_baris, __susun_respons, status_respons, susun_respons |
| `standar` | [`sandi`](../pustaka/standar/sandi.un) | Terdata, belum diporting | __geser_huruf, geser_huruf |
| `standar` | [`sapa`](../pustaka/standar/sapa.un) | Terdata, belum diporting | halo |
| `standar` | [`semafor`](../pustaka/standar/semafor.un) | Terdata, belum diporting | jatah_baru, jatah_coba, jatah_ambil, jatah_lepas, jatah_sisa, jatah_buang |
| `standar` | [`sementara`](../pustaka/standar/sementara.un) | Terdata, belum diporting | buat_folder_sementara, hapus_folder_sementara |
| `standar` | [`serialisasi`](../pustaka/standar/serialisasi.un) | Terdata, belum diporting | teks_ke_larik |
| `standar` | [`sertifikat`](../pustaka/standar/sertifikat.un) | Terdata, belum diporting | __b64_nilai, pem_ke_der, der_jenis, der_kepala, der_panjang |
| `standar` | [`simpul`](../pustaka/standar/simpul.un) | Terdata, belum diporting | simpul_baru, simpul_nilai, simpul_lanjut, rantai_panjang, rantai_balik |
| `standar` | [`singgahan`](../pustaka/standar/singgahan.un) | Terdata, belum diporting | singgah_baru, __singgah_letak, __singgah_sentuh, singgah_isi, singgah_ambil, singgah_banyak |
| `standar` | [`sinkronisasi`](../pustaka/standar/sinkronisasi.un) | Terdata, belum diporting | tanda_baru, tanda_nyalakan, tanda_sudah, tanda_tunggu, tanda_buang, hitungmundur_baru, hitungmundur_turun, hitungmundur_tunggu, hitungmundur_buang, sekali_baru … (+2) |
| `standar` | [`sinkronwaktu`](../pustaka/standar/sinkronwaktu.un) | Terdata, belum diporting | selisih_jam, tunda_jalan, detik_terkoreksi |
| `standar` | [`skema`](../pustaka/standar/skema.un) | Terdata, belum diporting | punya_kunci, kunci_hilang |
| `standar` | [`soket`](../pustaka/standar/soket.un) | Terdata, belum diporting | soket_buat, soket_tutup, __soket_alamat, soket_ikat_lokal, soket_port, soket_tulis, soket_baca, soket_pasangan |
| `standar` | [`soketweb`](../pustaka/standar/soketweb.un) | Terdata, belum diporting | __xor_byte, bingkai_teks, __buka_bingkai, buka_bingkai |
| `standar` | [`sql`](../pustaka/standar/sql.un) | Terdata, belum diporting | __sql_tempel, __sql_nilai, __kutip_sql, __susun_pilih, __susun_sisip, kutip_sql, susun_pilih, susun_sisip |
| `standar` | [`statistika`](../pustaka/standar/statistika.un) | Runtime parsial | jumlah_data, rata_rata, data_terkecil, data_terbesar, modus |
| `standar` | [`suratelektronik`](../pustaka/standar/suratelektronik.un) | Terdata, belum diporting | __di_at, __se_potong, __se_tempel, __se_baris, __susun_surel, nama_surel, domain_surel, susun_surel |
| `standar` | [`tabel`](../pustaka/standar/tabel.un) | Terdata, belum diporting | tabel_baru, tabel_isi, tabel_ambil, tabel_jumlah_kolom, tabel_cari |
| `standar` | [`tandadigital`](../pustaka/standar/tandadigital.un) | Terdata, belum diporting | __td_d, __td_d2, __td_bx, __td_by, __td_si, __td_l, __s5_tetap, __s5_awal, __s5_geser, __s5_putar … (+21) |
| `standar` | [`tanggal`](../pustaka/standar/tanggal.un) | Terdata, belum diporting | __pecah_tanggal, tahun_dari, bulan_dari, hari_dari, detik_epok, __dua_angka, __tanggal_teks, tanggal_teks |
| `standar` | [`tataaksara`](../pustaka/standar/tataaksara.un) | Terdata, belum diporting | __judulkan, judulkan |
| `standar` | [`tcp`](../pustaka/standar/tcp.un) | Terdata, belum diporting | tcp_dengar_lokal, tcp_hubungi, tcp_jawab |
| `standar` | [`teks`](../pustaka/standar/teks.un) | Runtime parsial | __panjang, __sama, panjang, teks_sama, __gabung, __cetak, __salin, potong, __cari, cari … (+12) |
| `standar` | [`templat`](../pustaka/standar/templat.un) | Terdata, belum diporting | __cocok_di, __ganti_isi, ganti_semua, isi_templat |
| `standar` | [`terminal`](../pustaka/standar/terminal.un) | Terdata, belum diporting | __ansi, teks_merah, teks_hijau, teks_kuning, teks_biru |
| `standar` | [`tipe`](../pustaka/standar/tipe.un) | Terdata, belum diporting | __sama_tipe, tebak_tipe |
| `standar` | [`tipemedia`](../pustaka/standar/tipemedia.un) | Terdata, belum diporting | __akhiran_media, tipe_media |
| `standar` | [`token`](../pustaka/standar/token.un) | Terdata, belum diporting | __susun_token, token_sah, susun_token |
| `standar` | [`tolokukur`](../pustaka/standar/tolokukur.un) | Terdata, belum diporting | tolok_baru, tolok_catat, tolok_rata, tolok_tercepat, tolok_terlambat |
| `standar` | [`toml`](../pustaka/standar/toml.un) | Terdata, belum diporting | __toml_ambil, toml_ambil |
| `standar` | [`transaksi`](../pustaka/standar/transaksi.un) | Terdata, belum diporting | __salin_sel, transaksi_mulai, transaksi_batal, transaksi_simpan |
| `standar` | [`trigonometri`](../pustaka/standar/trigonometri.un) | Terdata, belum diporting | __sin_setengah, sin_derajat, cos_derajat, tan_derajat |
| `standar` | [`tugas`](../pustaka/standar/tugas.un) | Terdata, belum diporting | tugas_baru, tugas_mulai, tugas_hasil, tugas_keadaan, tugas_buang |
| `standar` | [`tumpukan`](../pustaka/standar/tumpukan.un) | Runtime parsial | tumpukan_baru, dorong, isi_tumpukan, lihat_atas, ambil_atas |
| `standar` | [`tupel`](../pustaka/standar/tupel.un) | Terdata, belum diporting | tupel_baru, tupel_banyak, tupel_isi, tupel_ambil |
| `standar` | [`udp`](../pustaka/standar/udp.un) | Terdata, belum diporting | udp_buka_lokal, udp_kirim_lokal, udp_ambil |
| `standar` | [`ui`](../pustaka/standar/ui.un) | Terdata, belum diporting | formulir, isian, tombol_kirim, menu, daftar, butir, __heksa, __nilai, nilai_isian |
| `standar` | [`ukuran`](../pustaka/standar/ukuran.un) | Terdata, belum diporting | byte_per_angka, byte_larik, byte_teks, __ukuran_manusia, ukuran_manusia |
| `standar` | [`unicode`](../pustaka/standar/unicode.un) | Terdata, belum diporting | __tulis_kode, huruf_dari_kode |
| `standar` | [`uri`](../pustaka/standar/uri.un) | Terdata, belum diporting | __uri_awal_tuan, __uri_henti, __uri_potong, __skema_uri, __tuan_uri, __jalur_uri, __kueri_uri, port_uri, skema_uri, tuan_uri … (+2) |
| `standar` | [`url`](../pustaka/standar/url.un) | Terdata, belum diporting | __url_aman, __url_heksa, __url_angka, __enkode_url, __dekode_url, enkode_url, dekode_url |
| `standar` | [`utas`](../pustaka/standar/utas.un) | Terdata, belum diporting | utas_masuk_dalam, utas_baru, utas_jalan, utas_tunggu, utas_giliran, utas_aku |
| `standar` | [`utf16`](../pustaka/standar/utf16.un) | Terdata, belum diporting | panjang_utf16, utf16_atas, utf16_bawah, gabung_utf16 |
| `standar` | [`utf8`](../pustaka/standar/utf8.un) | Terdata, belum diporting | jumlah_huruf_utf8, kode_utf8 |
| `standar` | [`varian`](../pustaka/standar/varian.un) | Terdata, belum diporting | __varian, varian_dari_angka, varian_dari_teks, varian_jenis, varian_angka, __varian_teks, varian_teks |
| `standar` | [`vektor`](../pustaka/standar/vektor.un) | Terdata, belum diporting | hasil_titik, tambah_vektor, kurang_vektor, kali_skalar, panjang_kuadrat |
| `standar` | [`verifikasi`](../pustaka/standar/verifikasi.un) | Terdata, belum diporting | tanda_cocok |
| `standar` | [`versi`](../pustaka/standar/versi.un) | Terdata, belum diporting | __bagian_versi, banding_versi |
| `standar` | [`waktu`](../pustaka/standar/waktu.un) | Runtime parsial | detik_sekarang, jam_sekarang, menit_sekarang, tidur_milidetik |
| `standar` | [`xml`](../pustaka/standar/xml.un) | Terdata, belum diporting | __letak_tag, ada_tag, __isi_tag, isi_tag |
| `standar` | [`yaml`](../pustaka/standar/yaml.un) | Terdata, belum diporting | __yaml_ambil, yaml_ambil |
| `standar` | [`zona`](../pustaka/standar/zona.un) | Terdata, belum diporting | ke_wib, ke_wita, ke_wit, jam_di, menit_di |
| `linux` | [`acak`](../pustaka/linux/acak.un) | Terdata, belum diporting | isi_acak |
| `linux` | [`afinitasprosesor`](../pustaka/linux/afinitasprosesor.un) | Terdata, belum diporting | inti_sekarang |
| `linux` | [`alamat`](../pustaka/linux/alamat.un) | Terdata, belum diporting | tukar_byte16, tukar_byte32 |
| `linux` | [`alokasimemori`](../pustaka/linux/alokasimemori.un) | Terdata, belum diporting | batas_data, tambah_data |
| `linux` | [`antarmukajaringan`](../pustaka/linux/antarmukajaringan.un) | Terdata, belum diporting | __amj_isi, __amj_angka, banyak_antarmuka, mtu_lokal |
| `linux` | [`antreanmasukankeluaran`](../pustaka/linux/antreanmasukankeluaran.un) | Terdata, belum diporting | tulis_dua |
| `linux` | [`arsitektur`](../pustaka/linux/arsitektur.un) | Terdata, belum diporting | salin_arsitektur |
| `linux` | [`atributluas`](../pustaka/linux/atributluas.un) | Terdata, belum diporting | atribut_berkas_tulis, atribut_berkas_baca, atribut_berkas_hapus |
| `linux` | [`awalnyala`](../pustaka/linux/awalnyala.un) | Terdata, belum diporting | detik_sejak_nyala |
| `linux` | [`awalram`](../pustaka/linux/awalram.un) | Terdata, belum diporting | ada_awal_ram |
| `linux` | [`batasmemori`](../pustaka/linux/batasmemori.un) | Terdata, belum diporting | __batas, batas_ruang_alamat, batas_tumpukan_memori, batas_berkas_terbuka |
| `linux` | [`baterai`](../pustaka/linux/baterai.un) | Terdata, belum diporting | __btr_angka, __btr_baris, persen_baterai, suhu_baterai, keadaan_baterai |
| `linux` | [`berkas`](../pustaka/linux/berkas.un) | Terdata, belum diporting | buka_fd, baca_fd, tulis_fd, geser_fd, tutup_fd |
| `linux` | [`berkasinti`](../pustaka/linux/berkasinti.un) | Terdata, belum diporting | sinkron_berkas, sinkron_data |
| `linux` | [`berkasmaya`](../pustaka/linux/berkasmaya.un) | Terdata, belum diporting | di_berkas_proc |
| `linux` | [`bus`](../pustaka/linux/bus.un) | Terdata, belum diporting | __bsx_isi, banyak_jenis_bus |
| `linux` | [`daya`](../pustaka/linux/daya.un) | Terdata, belum diporting | __dya_baris, mode_tidur_tersedia |
| `linux` | [`direktori`](../pustaka/linux/direktori.un) | Terdata, belum diporting | buat_dir, hapus_dir, pindah_dir |
| `linux` | [`elf`](../pustaka/linux/elf.un) | Terdata, belum diporting | __aux_elf, jumlah_segmen_program, byte_entri_segmen |
| `linux` | [`ethernet`](../pustaka/linux/ethernet.un) | Terdata, belum diporting | __eth_angka, ada_ethernet, kecepatan_ethernet |
| `linux` | [`gpio`](../pustaka/linux/gpio.un) | Terdata, belum diporting | __gpo_isi, ada_gpio, banyak_isi_gpio |
| `linux` | [`grupproses`](../pustaka/linux/grupproses.un) | Terdata, belum diporting | grup_proses, sesi_proses |
| `linux` | [`halaman`](../pustaka/linux/halaman.un) | Terdata, belum diporting | __aux_halaman, ukuran_halaman |
| `linux` | [`halamanbesar`](../pustaka/linux/halamanbesar.un) | Terdata, belum diporting | ukuran_halaman_besar_kb |
| `linux` | [`interupsi`](../pustaka/linux/interupsi.un) | Terdata, belum diporting | __itr_hitung, baris_interupsi |
| `linux` | [`inti`](../pustaka/linux/inti.un) | Terdata, belum diporting | salin_versi_inti |
| `linux` | [`ipc`](../pustaka/linux/ipc.un) | Terdata, belum diporting | pasangan_soket, ujung_satu, ujung_dua |
| `linux` | [`ipv4`](../pustaka/linux/ipv4.un) | Terdata, belum diporting | isi_alamat_ipv4, port_alamat |
| `linux` | [`ipv6`](../pustaka/linux/ipv6.un) | Terdata, belum diporting | buat_soket_ipv6 |
| `linux` | [`isolasi`](../pustaka/linux/isolasi.un) | Terdata, belum diporting | __isl_isi, __isl_baris, banyak_ruang_nama, kelompok_kendali |
| `linux` | [`izinakses`](../pustaka/linux/izinakses.un) | Terdata, belum diporting | boleh_baca, boleh_tulis, boleh_jalan, ubah_izin |
| `linux` | [`jaringan`](../pustaka/linux/jaringan.un) | Terdata, belum diporting | jadikan_tanpa_tunggu |
| `linux` | [`kapabilitasproses`](../pustaka/linux/kapabilitasproses.un) | Terdata, belum diporting | kapabilitas_efektif |
| `linux` | [`keamanan`](../pustaka/linux/keamanan.un) | Terdata, belum diporting | bisa_dibuang, larang_dibuang |
| `linux` | [`kebocoranmemori`](../pustaka/linux/kebocoranmemori.un) | Terdata, belum diporting | halaman_terpakai, selisih_halaman |
| `linux` | [`kelaspelaksanaan`](../pustaka/linux/kelaspelaksanaan.un) | Terdata, belum diporting | prioritas_tertinggi, prioritas_terendah |
| `linux` | [`keluaran`](../pustaka/linux/keluaran.un) | Terdata, belum diporting | tulis_keluaran, tulis_galat |
| `linux` | [`kemampuan`](../pustaka/linux/kemampuan.un) | Terdata, belum diporting | __kmp_status, kemampuan_efektif, kemampuan_diizinkan |
| `linux` | [`kendalagrup`](../pustaka/linux/kendalagrup.un) | Terdata, belum diporting | baca_cgroup |
| `linux` | [`kendalapekerjaan`](../pustaka/linux/kendalapekerjaan.un) | Terdata, belum diporting | kelompok_proses, sesi_kendali |
| `linux` | [`kerangkakeamanan`](../pustaka/linux/kerangkakeamanan.un) | Terdata, belum diporting | __krk_baris, ada_selinux, konteks_keamanan |
| `linux` | [`kerusakan`](../pustaka/linux/kerusakan.un) | Terdata, belum diporting | __rsk_baris, pola_berkas_inti |
| `linux` | [`keterhubungan`](../pustaka/linux/keterhubungan.un) | Terdata, belum diporting | __kth_hitung, banyak_titik_pasang |
| `linux` | [`konsol`](../pustaka/linux/konsol.un) | Terdata, belum diporting | adalah_terminal |
| `linux` | [`konteks`](../pustaka/linux/konteks.un) | Terdata, belum diporting | __pergantian, pergantian_sukarela, pergantian_paksa |
| `linux` | [`kuota`](../pustaka/linux/kuota.un) | Terdata, belum diporting | batas_ukuran_berkas |
| `linux` | [`layananawal`](../pustaka/linux/layananawal.un) | Terdata, belum diporting | __lya_baris, nama_layanan_awal |
| `linux` | [`layarbingkai`](../pustaka/linux/layarbingkai.un) | Terdata, belum diporting | ada_layar_bingkai |
| `linux` | [`layartampilan`](../pustaka/linux/layartampilan.un) | Terdata, belum diporting | __lyt_isi, banyak_jalur_tampilan |
| `linux` | [`masukan`](../pustaka/linux/masukan.un) | Terdata, belum diporting | baca_masukan |
| `linux` | [`masukankeluaran`](../pustaka/linux/masukankeluaran.un) | Terdata, belum diporting | baca_di, tulis_di |
| `linux` | [`memori`](../pustaka/linux/memori.un) | Terdata, belum diporting | petakan, lepas, lindungi, isi_memori, salin_memori |
| `linux` | [`memoribersama`](../pustaka/linux/memoribersama.un) | Terdata, belum diporting | petakan_bersama, lepas_bersama |
| `linux` | [`memoribersamaantarproses`](../pustaka/linux/memoribersamaantarproses.un) | Terdata, belum diporting | bersama_buat, bersama_pasang, bersama_lepas |
| `linux` | [`memorifisik`](../pustaka/linux/memorifisik.un) | Terdata, belum diporting | __info_ram, ram_total_kb, ram_bebas_kb |
| `linux` | [`memoriterpetakan`](../pustaka/linux/memoriterpetakan.un) | Terdata, belum diporting | sinkron_peta |
| `linux` | [`memorivirtual`](../pustaka/linux/memorivirtual.un) | Terdata, belum diporting | __statm, halaman_virtual, halaman_di_ram |
| `linux` | [`modulinti`](../pustaka/linux/modulinti.un) | Terdata, belum diporting | __mdi_hitung, banyak_modul_inti |
| `linux` | [`namajaringan`](../pustaka/linux/namajaringan.un) | Terdata, belum diporting | salin_nama_mesin |
| `linux` | [`nirkabel`](../pustaka/linux/nirkabel.un) | Terdata, belum diporting | __nrk_baris, ada_nirkabel, keadaan_nirkabel |
| `linux` | [`numa`](../pustaka/linux/numa.un) | Terdata, belum diporting | __nma_isi, ada_numa |
| `linux` | [`paket`](../pustaka/linux/paket.un) | Terdata, belum diporting | jumlah_periksa_internet |
| `linux` | [`panggilanlangsung`](../pustaka/linux/panggilanlangsung.un) | Terdata, belum diporting | panggil6 |
| `linux` | [`panggilansistem`](../pustaka/linux/panggilansistem.un) | Terdata, belum diporting | panggil0, panggil1, panggil2, panggil3 |
| `linux` | [`pci`](../pustaka/linux/pci.un) | Terdata, belum diporting | __pci_isi, banyak_perangkat_pci |
| `linux` | [`pemantauanproses`](../pustaka/linux/pemantauanproses.un) | Terdata, belum diporting | ada_proses |
| `linux` | [`pemantauperistiwa`](../pustaka/linux/pemantauperistiwa.un) | Terdata, belum diporting | siap_dibaca |
| `linux` | [`pemasangan`](../pustaka/linux/pemasangan.un) | Terdata, belum diporting | jumlah_pemasangan |
| `linux` | [`pembagianmemori`](../pustaka/linux/pembagianmemori.un) | Terdata, belum diporting | berkas_memori |
| `linux` | [`pembatasan`](../pustaka/linux/pembatasan.un) | Terdata, belum diporting | mode_pembatasan, tanpa_hak_baru |
| `linux` | [`pembebasanmemori`](../pustaka/linux/pembebasanmemori.un) | Terdata, belum diporting | buang_halaman |
| `linux` | [`pemeriksaan`](../pustaka/linux/pemeriksaan.un) | Terdata, belum diporting | status_angka |
| `linux` | [`pemeriksaanhak`](../pustaka/linux/pemeriksaanhak.un) | Terdata, belum diporting | __phk_status, hak_baru_dilarang, batas_kemampuan |
| `linux` | [`pemetaanberkas`](../pustaka/linux/pemetaanberkas.un) | Terdata, belum diporting | petakan_berkas, lepas_berkas |
| `linux` | [`pemetaanmemori`](../pustaka/linux/pemetaanmemori.un) | Terdata, belum diporting | perbesar_petak |
| `linux` | [`pemuatanbiner`](../pustaka/linux/pemuatanbiner.un) | Terdata, belum diporting | __pmb_kecil, segmen_berjenis |
| `linux` | [`penelusur`](../pustaka/linux/penelusur.un) | Terdata, belum diporting | pid_penelusur |
| `linux` | [`pengaitbiner`](../pustaka/linux/pengaitbiner.un) | Terdata, belum diporting | __pkb_kecil, __penafsir_elf, penafsir_elf |
| `linux` | [`pengalokasihalaman`](../pustaka/linux/pengalokasihalaman.un) | Terdata, belum diporting | halaman_ada_di_ram |
| `linux` | [`pengamataninti`](../pustaka/linux/pengamataninti.un) | Terdata, belum diporting | __pgi_baris, versi_inti |
| `linux` | [`pengamatjaringan`](../pustaka/linux/pengamatjaringan.un) | Terdata, belum diporting | __pgj_cari, __pgj_baca, byte_diterima, byte_terkirim |
| `linux` | [`pengaturwaktu`](../pustaka/linux/pengaturwaktu.un) | Terdata, belum diporting | alarm_baru, alarm_setel, alarm_cek |
| `linux` | [`penggerak`](../pustaka/linux/penggerak.un) | Terdata, belum diporting | __pgk_hitung, baris_penggerak |
| `linux` | [`penghentianproses`](../pustaka/linux/penghentianproses.un) | Terdata, belum diporting | akhiri_semua |
| `linux` | [`pengirimperistiwa`](../pustaka/linux/pengirimperistiwa.un) | Terdata, belum diporting | peristiwa_baru, kirim_peristiwa, ambil_peristiwa |
| `linux` | [`pengolahgrafis`](../pustaka/linux/pengolahgrafis.un) | Terdata, belum diporting | ada_pengolah_grafis_linux |
| `linux` | [`pengunci`](../pustaka/linux/pengunci.un) | Terdata, belum diporting | kunci_berkas, coba_kunci_berkas, buka_kunci_berkas |
| `linux` | [`penguncian`](../pustaka/linux/penguncian.un) | Terdata, belum diporting | bangunkan_penunggu |
| `linux` | [`penguncianmemori`](../pustaka/linux/penguncianmemori.un) | Terdata, belum diporting | kunci_memori, buka_kunci_memori |
| `linux` | [`penjadwal`](../pustaka/linux/penjadwal.un) | Terdata, belum diporting | beri_giliran, kebijakan_jadwal |
| `linux` | [`penyaringpanggilan`](../pustaka/linux/penyaringpanggilan.un) | Terdata, belum diporting | __pyp_status, mode_penyaring_panggilan |
| `linux` | [`perangkat`](../pustaka/linux/perangkat.un) | Terdata, belum diporting | __prk_isi, banyak_kelas_perangkat |
| `linux` | [`perangkatacak`](../pustaka/linux/perangkatacak.un) | Terdata, belum diporting | byte_perangkat_acak |
| `linux` | [`perangkatblok`](../pustaka/linux/perangkatblok.un) | Terdata, belum diporting | adalah_perangkat_blok |
| `linux` | [`perangkatkarakter`](../pustaka/linux/perangkatkarakter.un) | Terdata, belum diporting | adalah_perangkat_karakter |
| `linux` | [`perangkatmanusia`](../pustaka/linux/perangkatmanusia.un) | Terdata, belum diporting | __pmn_isi, banyak_hidraw |
| `linux` | [`perangkatmaya`](../pustaka/linux/perangkatmaya.un) | Terdata, belum diporting | __buka_dev, buka_nol, buka_hampa |
| `linux` | [`peristiwamasukan`](../pustaka/linux/peristiwamasukan.un) | Terdata, belum diporting | __prm_isi, banyak_perangkat_masukan |
| `linux` | [`perlindunganhalaman`](../pustaka/linux/perlindunganhalaman.un) | Terdata, belum diporting | jadikan_baca_saja, jadikan_baca_tulis |
| `linux` | [`perpindahankonteks`](../pustaka/linux/perpindahankonteks.un) | Terdata, belum diporting | __pkn_status, pindah_konteks_sukarela, pindah_konteks_paksa |
| `linux` | [`pertukaranmemori`](../pustaka/linux/pertukaranmemori.un) | Terdata, belum diporting | __info_tukar, tukar_total_kb, tukar_bebas_kb |
| `linux` | [`perutean`](../pustaka/linux/perutean.un) | Terdata, belum diporting | __prt_hitung, baris_rute |
| `linux` | [`pipa`](../pustaka/linux/pipa.un) | Terdata, belum diporting | buat_pipa, ujung_baca, ujung_tulis |
| `linux` | [`pipabernama`](../pustaka/linux/pipabernama.un) | Terdata, belum diporting | buat_pipa_bernama |
| `linux` | [`pohonperangkat`](../pustaka/linux/pohonperangkat.un) | Terdata, belum diporting | __pph_baris, model_perangkat |
| `linux` | [`prioritas`](../pustaka/linux/prioritas.un) | Terdata, belum diporting | prioritas, atur_prioritas |
| `linux` | [`proses`](../pustaka/linux/proses.un) | Terdata, belum diporting | id_proses, id_induk, id_pengguna, kirim_sinyal, keluar |
| `linux` | [`prosesor`](../pustaka/linux/prosesor.un) | Terdata, belum diporting | jumlah_prosesor |
| `linux` | [`relokasibiner`](../pustaka/linux/relokasibiner.un) | Terdata, belum diporting | __rlk_baca32, __rlk_tulis32, relokasi_relatif, relokasi_lompat, kata_instruksi |
| `linux` | [`ruangalamat`](../pustaka/linux/ruangalamat.un) | Terdata, belum diporting | jumlah_wilayah_memori |
| `linux` | [`ruanginti`](../pustaka/linux/ruanginti.un) | Terdata, belum diporting | __rgi_angka, nomor_proses_tertinggi, utas_terbanyak |
| `linux` | [`ruangnama`](../pustaka/linux/ruangnama.un) | Terdata, belum diporting | __nomor_ruang, ruang_nama_proses, ruang_nama_jaringan |
| `linux` | [`ruangpengguna`](../pustaka/linux/ruangpengguna.un) | Terdata, belum diporting | id_grup, id_pengguna_efektif, id_grup_efektif |
| `linux` | [`ruangpenyimpanan`](../pustaka/linux/ruangpenyimpanan.un) | Terdata, belum diporting | __info_penyimpanan, total_kb, kosong_kb |
| `linux` | [`semafor`](../pustaka/linux/semafor.un) | Terdata, belum diporting | semafor_baru, semafor_naik, semafor_turun |
| `linux` | [`simpulberkas`](../pustaka/linux/simpulberkas.un) | Terdata, belum diporting | __stat_simpul, nomor_simpul, jumlah_tautan |
| `linux` | [`singgahanprosesor`](../pustaka/linux/singgahanprosesor.un) | Terdata, belum diporting | __sgp_angka, __sgp_baris, tingkat_singgahan_nol, ukuran_singgahan_nol |
| `linux` | [`sinyal`](../pustaka/linux/sinyal.un) | Terdata, belum diporting | __atur_tahan, tahan_sinyal, lepas_sinyal, sinyal_tertunda |
| `linux` | [`sinyalwaktu`](../pustaka/linux/sinyalwaktu.un) | Terdata, belum diporting | pasang_alarm, sisa_alarm |
| `linux` | [`sistemberkas`](../pustaka/linux/sistemberkas.un) | Terdata, belum diporting | ganti_nama, pangkas_berkas, sinkron_semua |
| `linux` | [`soket`](../pustaka/linux/soket.un) | Terdata, belum diporting | buat_soket, ikat_soket, dengarkan_soket, terima_soket, hubungkan_soket, tutup_soket |
| `linux` | [`suara`](../pustaka/linux/suara.un) | Terdata, belum diporting | __sra_hitung, ada_suara_linux, baris_kartu_suara |
| `linux` | [`tabelhalaman`](../pustaka/linux/tabelhalaman.un) | Terdata, belum diporting | nomor_halaman, geser_halaman, indeks_tabel |
| `linux` | [`tcp`](../pustaka/linux/tcp.un) | Terdata, belum diporting | __tcp_alamat, tcp_port, tcp_dengar, tcp_sambung, tcp_terima |
| `linux` | [`termal`](../pustaka/linux/termal.un) | Terdata, belum diporting | __trm_angka, __trm_baris, suhu_zona_nol, jenis_zona_nol |
| `linux` | [`terminal`](../pustaka/linux/terminal.un) | Terdata, belum diporting | __ukuran_layar, tinggi_terminal, lebar_terminal, bersihkan_layar |
| `linux` | [`terminalsemu`](../pustaka/linux/terminalsemu.un) | Terdata, belum diporting | buka_terminal_semu |
| `linux` | [`titikmasuk`](../pustaka/linux/titikmasuk.un) | Terdata, belum diporting | __aux_masuk, alamat_masuk |
| `linux` | [`udp`](../pustaka/linux/udp.un) | Terdata, belum diporting | __udp_alamat, udp_port, udp_ikat, udp_kirim, udp_terima |
| `linux` | [`usb`](../pustaka/linux/usb.un) | Terdata, belum diporting | __usl_isi, banyak_perangkat_usb |
| `linux` | [`versi`](../pustaka/linux/versi.un) | Terdata, belum diporting | __angka_versi, versi_utama, versi_minor |
| `linux` | [`waktu`](../pustaka/linux/waktu.un) | Terdata, belum diporting | jam_kernel, tidur_nano |
| `platform` | [`aarch64`](../pustaka/platform/aarch64.un) | Terdata, belum diporting | di_aarch64 |
| `platform` | [`abi`](../pustaka/platform/abi.un) | Terdata, belum diporting | lebar_register, perataan_tumpukan, argumen_lewat_register |
| `platform` | [`android`](../pustaka/platform/android.un) | Terdata, belum diporting | di_android, versi_kernel |
| `platform` | [`androidarm64`](../pustaka/platform/androidarm64.un) | Terdata, belum diporting | di_androidarm64 |
| `platform` | [`antarmukabiner`](../pustaka/platform/antarmukabiner.un) | Terdata, belum diporting | __baca_abi, lebar_elf |
| `platform` | [`arm32`](../pustaka/platform/arm32.un) | Terdata, belum diporting | di_arm32 |
| `platform` | [`arm64`](../pustaka/platform/arm64.un) | Terdata, belum diporting | di_arm64, lebar_penunjuk |
| `platform` | [`atomik`](../pustaka/platform/atomik.un) | Terdata, belum diporting | __aux_atomik, ada_atomik_lse |
| `platform` | [`berkas`](../pustaka/platform/berkas.un) | Terdata, belum diporting | pemisah_jalur, panjang_nama_maksimum |
| `platform` | [`bluetooth`](../pustaka/platform/bluetooth.un) | Terdata, belum diporting | ada_pustaka_bluetooth |
| `platform` | [`elf`](../pustaka/platform/elf.un) | Terdata, belum diporting | mesin_elf, berkas_elf |
| `platform` | [`fituratomik`](../pustaka/platform/fituratomik.un) | Terdata, belum diporting | __atm_hwcap, ada_muatan_berurutan_rcpc, ada_atomik_tak_selaras |
| `platform` | [`fiturcpu`](../pustaka/platform/fiturcpu.un) | Terdata, belum diporting | punya_fitur |
| `platform` | [`fiturkriptografi`](../pustaka/platform/fiturkriptografi.un) | Terdata, belum diporting | __aux_kripto, ada_aes, ada_sha1, ada_sha2, ada_crc32 |
| `platform` | [`formatbiner`](../pustaka/platform/formatbiner.un) | Terdata, belum diporting | jenis_biner |
| `platform` | [`freebsd`](../pustaka/platform/freebsd.un) | Terdata, belum diporting | di_freebsd |
| `platform` | [`instruksi`](../pustaka/platform/instruksi.un) | Terdata, belum diporting | byte_per_instruksi, baca_instruksi |
| `platform` | [`izin`](../pustaka/platform/izin.un) | Terdata, belum diporting | bisa_tulis_penyimpanan_bersama |
| `platform` | [`jaringan`](../pustaka/platform/jaringan.un) | Terdata, belum diporting | sasaran_punya_wlan, sasaran_punya_seluler |
| `platform` | [`kamera`](../pustaka/platform/kamera.un) | Terdata, belum diporting | ada_pustaka_kamera |
| `platform` | [`keamanan`](../pustaka/platform/keamanan.un) | Terdata, belum diporting | sasaran_pakai_selinux, sasaran_pakai_apparmor |
| `platform` | [`keamananperangkat`](../pustaka/platform/keamananperangkat.un) | Terdata, belum diporting | __aux_aman, ada_autentikasi_penunjuk |
| `platform` | [`kesesuaian`](../pustaka/platform/kesesuaian.un) | Terdata, belum diporting | kernel_minimal |
| `platform` | [`layartampilan`](../pustaka/platform/layartampilan.un) | Terdata, belum diporting | __plt_baris, ukuran_layar_bingkai |
| `platform` | [`linux`](../pustaka/platform/linux.un) | Terdata, belum diporting | di_linux |
| `platform` | [`linuxarm64`](../pustaka/platform/linuxarm64.un) | Terdata, belum diporting | di_linuxarm64 |
| `platform` | [`loongarch64`](../pustaka/platform/loongarch64.un) | Terdata, belum diporting | di_loongarch64 |
| `platform` | [`macho`](../pustaka/platform/macho.un) | Terdata, belum diporting | __baca_macho, berkas_macho |
| `platform` | [`macos`](../pustaka/platform/macos.un) | Terdata, belum diporting | di_macos |
| `platform` | [`memori`](../pustaka/platform/memori.un) | Terdata, belum diporting | __info_memori, total_memori_mb, bebas_memori_mb |
| `platform` | [`mips64`](../pustaka/platform/mips64.un) | Terdata, belum diporting | di_mips64 |
| `platform` | [`neon`](../pustaka/platform/neon.un) | Terdata, belum diporting | __aux_neon, ada_neon |
| `platform` | [`netbsd`](../pustaka/platform/netbsd.un) | Terdata, belum diporting | di_netbsd |
| `platform` | [`nfc`](../pustaka/platform/nfc.un) | Terdata, belum diporting | ada_pustaka_nfc |
| `platform` | [`objek`](../pustaka/platform/objek.un) | Terdata, belum diporting | jenis_objek |
| `platform` | [`openbsd`](../pustaka/platform/openbsd.un) | Terdata, belum diporting | di_openbsd |
| `platform` | [`opengl`](../pustaka/platform/opengl.un) | Terdata, belum diporting | ada_opengl_es |
| `platform` | [`opengles`](../pustaka/platform/opengles.un) | Terdata, belum diporting | ada_opengles |
| `platform` | [`panggilan`](../pustaka/platform/panggilan.un) | Terdata, belum diporting | register_argumen, register_hasil, register_nomor_panggilan_kernel, register_dijaga |
| `platform` | [`panggilansistem`](../pustaka/platform/panggilansistem.un) | Terdata, belum diporting | nomor_buka, nomor_tutup, nomor_baca, nomor_tulis, nomor_keluar |
| `platform` | [`pe`](../pustaka/platform/pe.un) | Terdata, belum diporting | berkas_pe |
| `platform` | [`pemasangan`](../pustaka/platform/pemasangan.un) | Terdata, belum diporting | ada_pengelola_paket |
| `platform` | [`pembongkar`](../pustaka/platform/pembongkar.un) | Terdata, belum diporting | jenis_instruksi, register_tujuan |
| `platform` | [`pembongkaran`](../pustaka/platform/pembongkaran.un) | Terdata, belum diporting | __elf_angka, elf_mesin, elf_titik_masuk, elf_banyak_segmen, elf_banyak_bagian |
| `platform` | [`pemuat`](../pustaka/platform/pemuat.un) | Terdata, belum diporting | segmen_elf |
| `platform` | [`pengaturdaya`](../pustaka/platform/pengaturdaya.un) | Terdata, belum diporting | __pgd_angka, __pgd_baris, frekuensi_kini, frekuensi_tertinggi, pengatur_frekuensi |
| `platform` | [`pengaturwaktu`](../pustaka/platform/pengaturwaktu.un) | Terdata, belum diporting | detik_menyala |
| `platform` | [`pengecualian`](../pustaka/platform/pengecualian.un) | Terdata, belum diporting | sinyal_instruksi_salah, sinyal_bus, sinyal_hitung, sinyal_segmentasi, kode_keluar_sinyal |
| `platform` | [`pengelolasumberdaya`](../pustaka/platform/pengelolasumberdaya.un) | Terdata, belum diporting | memori_tersedia_kb |
| `platform` | [`pengolahgrafis`](../pustaka/platform/pengolahgrafis.un) | Terdata, belum diporting | ada_pengolah_grafis |
| `platform` | [`penjajaran`](../pustaka/platform/penjajaran.un) | Terdata, belum diporting | bulat_bawah, bulat_atas, sudah_sejajar |
| `platform` | [`penyimpanan`](../pustaka/platform/penyimpanan.un) | Terdata, belum diporting | ukuran_blok |
| `platform` | [`perakit`](../pustaka/platform/perakit.un) | Terdata, belum diporting | rakit_movz, rakit_add, rakit_sub, rakit_ret, rakit_nop, rakit_svc |
| `platform` | [`perangkatbergerak`](../pustaka/platform/perangkatbergerak.un) | Terdata, belum diporting | di_perangkat_bergerak |
| `platform` | [`powerpc64`](../pustaka/platform/powerpc64.un) | Terdata, belum diporting | di_powerpc64 |
| `platform` | [`proses`](../pustaka/platform/proses.un) | Terdata, belum diporting | jumlah_utas |
| `platform` | [`pustakaasli`](../pustaka/platform/pustakaasli.un) | Terdata, belum diporting | ada_pustaka_asli |
| `platform` | [`register`](../pustaka/platform/register.un) | Terdata, belum diporting | register_penunjuk_bingkai, register_tautan, register_tumpukan, register_sah |
| `platform` | [`relokasi`](../pustaka/platform/relokasi.un) | Terdata, belum diporting | seksi_elf |
| `platform` | [`riscv32`](../pustaka/platform/riscv32.un) | Terdata, belum diporting | di_riscv32 |
| `platform` | [`riscv64`](../pustaka/platform/riscv64.un) | Terdata, belum diporting | di_riscv64 |
| `platform` | [`s390x`](../pustaka/platform/s390x.un) | Terdata, belum diporting | di_s390x |
| `platform` | [`sensor`](../pustaka/platform/sensor.un) | Terdata, belum diporting | ada_pustaka_sensor |
| `platform` | [`sentuhan`](../pustaka/platform/sentuhan.un) | Terdata, belum diporting | __snt_isi, mungkin_ada_sentuhan |
| `platform` | [`simbol`](../pustaka/platform/simbol.un) | Terdata, belum diporting | indeks_nama_seksi |
| `platform` | [`simd`](../pustaka/platform/simd.un) | Terdata, belum diporting | __aux_simd, ada_simd |
| `platform` | [`singgahan`](../pustaka/platform/singgahan.un) | Terdata, belum diporting | __sgh_angka, lebar_baris_singgahan |
| `platform` | [`suara`](../pustaka/platform/suara.un) | Terdata, belum diporting | ada_aaudio |
| `platform` | [`susunanmemori`](../pustaka/platform/susunanmemori.un) | Terdata, belum diporting | __aux_susunan, ukuran_halaman_mesin, alamat_segmen_program |
| `platform` | [`sve`](../pustaka/platform/sve.un) | Terdata, belum diporting | __aux_sve, ada_sve |
| `platform` | [`tataregister`](../pustaka/platform/tataregister.un) | Terdata, belum diporting | peran_register |
| `platform` | [`tautan`](../pustaka/platform/tautan.un) | Terdata, belum diporting | tertaut_statis |
| `platform` | [`thumb`](../pustaka/platform/thumb.un) | Terdata, belum diporting | panjang_thumb |
| `platform` | [`urutanbytebesar`](../pustaka/platform/urutanbytebesar.un) | Terdata, belum diporting | baca_besar16, baca_besar32, tulis_besar32 |
| `platform` | [`urutanbytekecil`](../pustaka/platform/urutanbytekecil.un) | Terdata, belum diporting | baca_kecil16, baca_kecil32, tulis_kecil32 |
| `platform` | [`usb`](../pustaka/platform/usb.un) | Terdata, belum diporting | sasaran_punya_usb |
| `platform` | [`virtualisasi`](../pustaka/platform/virtualisasi.un) | Terdata, belum diporting | ada_virtualisasi |
| `platform` | [`vulkan`](../pustaka/platform/vulkan.un) | Terdata, belum diporting | ada_vulkan |
| `platform` | [`wasm32`](../pustaka/platform/wasm32.un) | Terdata, belum diporting | berkas_wasm |
| `platform` | [`wasm64`](../pustaka/platform/wasm64.un) | Terdata, belum diporting | di_wasm64 |
| `platform` | [`windows`](../pustaka/platform/windows.un) | Terdata, belum diporting | di_windows |
| `platform` | [`x86`](../pustaka/platform/x86.un) | Terdata, belum diporting | di_x86 |
| `platform` | [`x8664`](../pustaka/platform/x8664.un) | Terdata, belum diporting | di_x8664 |

Jumlah modul terdata: **441**.
Modul runtime parsial: **20**.
Modul yang belum dipindahkan: **421**.

Status runtime parsial berarti hanya fungsi yang tercatat pada bagian dokumentasi runtime yang benar-benar tersedia; bukan jaminan semua fungsi lama dari modul tersebut sudah dipindahkan. Periksa daftar fungsi pada `pustaka/manifest.json` dan catatan kemampuan runtime.
