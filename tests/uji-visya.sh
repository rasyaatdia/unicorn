#!/bin/bash
# bash tests/uji-visya.sh   (dari folder VieUnicorn)
K=${K:-$PWD/bibit/viesya-mini.elf}; SRC=${SRC:-$PWD/alat/vie-proyek.un}; J=${J:-}
W=$PWD/build/uji-visya; rm -rf $W; mkdir -p $W/bibit $W/build; ok=0; gagal=0
cp "$K" $W/bibit/viesya-mini.elf; chmod +x $W/bibit/viesya-mini.elf
$J "$K" < "$SRC" > $W/build/visya; chmod +x $W/build/visya
cp -r contoh-proyek $W/p; rm -rf $W/p/build
cd $W/p
printf '#arahan_sekali\ntetap SALAM = 100;\n' > ceo/ceo_utama.unh
printf ':fungsi dobel(n):\n    :kembalikan: n * 2;\n:tutup:\n' > karyawan/inti.un
printf 'program "VieUnicorn":\n:cetak: dobel(SALAM);\n:selesai\n:akhir\n' > program/utama.un
cek() { # nama, harapan (potongan teks), perintah visya...
  nama=$1; mau=$2; shift 2
  hasil=$($J $W/build/visya "$@" 2>&1 | tr '\n' '|')
  case "$hasil" in *"$mau"*) ok=$((ok+1));; *) gagal=$((gagal+1)); echo "BEDA $nama: $hasil";; esac
}
cek bangun        'jadi: build/vieunicorn.elf|'                 bangun
cek jalan-proyek  'jadi: build/vieunicorn.elf|200|'             jalankan
cek cek-saja      'belum ada yang dijalankan'                   cek
printf 'program "V":\n:cetak: 1;\nhitam;\n:selesai\n:akhir\n' > program/utama.un
cek galat-utama   'eror di program/utama.un baris 3: gimana'    bangun
[ -x build/vieunicorn.elf ] && ok=$((ok+1)) || { gagal=$((gagal+1)); echo "BEDA hasil-lama-hilang"; }
printf 'program "VieUnicorn":\n:cetak: dobel(SALAM);\n:selesai\n:akhir\n' > program/utama.un
printf '\nhitam;\n' > karyawan/grafis.un
cek galat-karyawan 'eror di karyawan/grafis.un baris 2: gimana'  bangun
printf ':fungsi dobel(x):\n    :kembalikan: x;\n:tutup:\n' > karyawan/grafis.un
cek fungsi-dobel  'nama fungsinya udah dipake'                  bangun
printf '#masukan <layar>\nprogram "H":\ntulis("halo");\nbaris_baru();\n:selesai\n:akhir\n' > ../halo.un
cp ../halo.un .
cek satu-file     'halo|'                                       jalankan halo.un
cek unh           '.unh itu buat dimasukin'                     jalankan ceo/ceo_utama.unh
cek bukan-un      'cuma file .un'                               jalankan unicorn.vie
cek hilang        'kagak ada'                                   jalankan hantu.un
printf 'program "R":\nhitam;\n:selesai\n:akhir\n' > rusak.un
cek galat-file    'eror di baris 2: gimana'                     jalankan rusak.un
[ ! -e build/jalan/rusak ] && [ ! -e build/jalan/rusak.baru ] && ok=$((ok+1)) || { gagal=$((gagal+1)); echo "BEDA sisa-rusak"; }
cek asing         'pake gini wok'                               terbang
printf 'program "VieUnicorn":\n:cetak: dobel(SALAM);\n:selesai\n:akhir\n' > program/utama.un
printf '\n' > karyawan/grafis.un
rm -f build/vieunicorn.elf uji/*
tes() { printf 'program "T":\n:jika dobel(2) bukan %s:\n    sistem(93, 1);\n:tutup:\n:selesai\n:akhir\n' "$2" > uji/$1.un; }
cek pasang-belum  'belum ada wok'                               pasang
cek uji-kosong    'kagak ada file uji'                          uji
tes b 4; tes a 4
cek uji-lolos     'LOLOS uji/a.un|LOLOS uji/b.un|uji selesai, lolos: 2|'  uji
[ "$(tr '\n' '|' < build/uji.unxt)" = 'judul = Laporan Uji||[uji]|uji/a.un = lolos|uji/b.un = lolos||[ringkasan]|lolos = 2|gagal = 0|belum = 0|' ] && ok=$((ok+1)) || { gagal=$((gagal+1)); echo "BEDA laporan"; }
tes a 5
cek uji-gagal     'GAGAL uji/a.un|'                             uji
[ "$(tr '\n' '|' < build/uji.unxt)" = 'judul = Laporan Uji||[uji]|uji/a.un = gagal||[ringkasan]|lolos = 0|gagal = 1|belum = 1|' ] && ok=$((ok+1)) || { gagal=$((gagal+1)); echo "BEDA laporan-gagal"; }
printf 'program "T":\nhitam;\n:selesai\n:akhir\n' > uji/a.un
cek uji-galat     'eror di uji/a.un baris 2: gimana'            uji
$J $W/build/visya bangun > /dev/null 2>&1
cek pasang        'hash salinan cocok|terpasang: hasil/VieUnicorn|'  pasang
cmp -s build/vieunicorn.elf hasil/VieUnicorn && [ -x hasil/VieUnicorn ] && ok=$((ok+1)) || { gagal=$((gagal+1)); echo "BEDA salinan"; }
for n in 0 55 56 64 100000; do
  head -c $n "$K" > build/vieunicorn.elf
  cek sha-$n "sha256: $(sha256sum build/vieunicorn.elf | cut -d' ' -f1)|" pasang
done
rm unicorn.vie
cek tanpa-vie     'unicorn.vie mana'                            bangun
cd $W/../..; rm -rf $W
echo "UJI VISYA: $ok OK, $gagal BEDA"
[ $gagal -eq 0 ]
