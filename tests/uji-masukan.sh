#!/bin/bash
# bash tests/uji-masukan.sh   (dari folder VieUnicorn)
K=${K:-$PWD/bibit/viesya-mini.elf}; W=build/uji-masukan; rm -rf $W; mkdir -p $W/ceo; ok=0; gagal=0
cd $W
echo "# proyek uji" > unicorn.vie
printf '#arahan_sekali\ntetap BATAS = 10;\nobjek::(A: jenis="x");\n' > ceo/anjai.unh
printf '#arahan_sekali\n#masukan "ceo/anjai.unh"\n:fungsi dobel(n):\n    :kembalikan: n * 2;\n:tutup:\n' > ceo/alat.unh
printf '#masukan "putar_b.unh"\n' > putar_a.unh; printf '#masukan "putar_a.unh"\n' > putar_b.unh
printf '# baris 1\n:fungsi rusak():\n    hitam;\n:tutup:\n' > ceo/rusak.unh
printf 'buat x = 1;\n:cetak: x;\n' > potong.un
coba() { # nama, harapan persis, isi program
  printf "$3" > p.un; "$K" < p.un > p.elf
  if [ "$(head -c 4 p.elf | tail -c 3)" = ELF ]; then chmod +x p.elf; hasil=$(./p.elf 2>&1 | tr '\n' '|'); else hasil=$(tr '\n' '|' < p.elf); fi
  if [ "$hasil" = "$2" ]; then ok=$((ok+1)); else gagal=$((gagal+1)); echo "BEDA $1: $hasil"; fi
}
AKHIR=':selesai\n:akhir\n'
coba di-atas      '10|20|'  '#masukan "ceo/anjai.unh"\n#masukan "ceo/alat.unh"\nprogram "P":\n:cetak: BATAS;\n:cetak: dobel(BATAS);\n'"$AKHIR"
coba di-dalam     '1|2|'    'program "P":\n#masukan "potong.un"\n:cetak: x + 1;\n'"$AKHIR"
coba sekali       '10|'     '#masukan "ceo/anjai.unh"\n#masukan "ceo/anjai.unh"\nprogram "P":\n:cetak: BATAS;\n'"$AKHIR"
coba komentar     '7|'      'program "P":\n# masukan "tidak-ada"\n#masukan nanti saja\n:cetak: 7;\n'"$AKHIR"
coba baris-utama  'eror di baris 4: gimana sih kocak! ( hitam ) itu buat apaan? maksud lu apa?|' '#masukan "ceo/alat.unh"\nprogram "P":\n:cetak: 1;\nhitam;\n'"$AKHIR"
coba baris-file   'eror di ceo/rusak.unh baris 3: gimana sih kocak! ( hitam ) itu buat apaan? maksud lu apa?|' '#masukan "ceo/rusak.unh"\nprogram "P":\n'"$AKHIR"
coba berputar     'eror di putar_b.unh baris 1: kocak, file ini muter masukin dirinya sendiri wok|' '#masukan "putar_a.unh"\nprogram "P":\n'"$AKHIR"
coba hilang       'eror di baris 1: lah file yang mau dimasukin kagak ada wok|' '#masukan "ceo/hantu.unh"\nprogram "P":\n'"$AKHIR"
coba bawaan       'eror di baris 2: bawaan itu kagak ada wok, adanya <layar> sama <standar.layar / teks / memori / linux / jaringan / html>|' 'program "P":\n#masukan <hantu>\n'"$AKHIR"
coba tanpa-kutip  'eror di baris 1: aduh bentuknya kudu ( #masukan file pake kutip ) wok|' '#masukan "ceo/anjai.unh\nprogram "P":\n'"$AKHIR"
rm unicorn.vie
coba tanpa-vie    'eror: bjir proyek yang pake ( #masukan ) wajib punya ( unicorn.vie ) di folder ini wok|' '#masukan "ceo/anjai.unh"\nprogram "P":\n'"$AKHIR"
coba kecil-bebas  '5|'      'program "P":\n:cetak: 5;\n'"$AKHIR"
cd ../..; rm -rf $W
echo "UJI MASUKAN: $ok OK, $gagal BEDA"
[ $gagal -eq 0 ]
