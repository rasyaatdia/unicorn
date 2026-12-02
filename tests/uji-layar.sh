#!/bin/bash
# bash tests/uji-layar.sh   (dari folder VieUnicorn)
K=${K:-$PWD/bibit/viesya-mini.elf}; W=build/uji-layar; rm -rf $W; mkdir -p $W; ok=0; gagal=0
cd $W
coba() { # nama, ketikan, harapan, program
  printf "$4" > p.un; "$K" < p.un > p.elf
  if [ "$(head -c 4 p.elf | tail -c 3)" = ELF ]; then chmod +x p.elf; hasil=$(printf "$2" | ./p.elf 2>&1 | tr '\n' '|'); else hasil=$(tr '\n' '|' < p.elf); fi
  if [ "$hasil" = "$3" ]; then ok=$((ok+1)); else gagal=$((gagal+1)); echo "BEDA $1: $hasil"; fi
}
A='#masukan <layar>\nprogram "P":\n'; Z=':selesai\n:akhir\n'
coba tulis      ''            'halo dunia|'        "$A"'buat r = tulis("halo ");\nubah r = tulis("dunia");\nubah r = baris_baru();\n'"$Z"
coba angka      ''            '0 -45 1200|'        "$A"'buat r = tulis_angka(0);\nubah r = tulis(" ");\nubah r = tulis_angka(0 - 45);\nubah r = tulis(" ");\nubah r = tulis_angka(1200);\nubah r = baris_baru();\n'"$Z"
coba baca-angka '  12 x\n-7\n' '12|-7|0|'          "$A"':cetak: baca_angka();\n:cetak: baca_angka();\n:cetak: baca_angka();\n'"$Z"
coba baca-baris 'budi\r\n\n'  '4 budi|0 |-1 |'     "$A"'buat w = larik(4);\nbuat i = 0;\n:selama i kurang dari 3:\nbuat n = baca_baris(w, 32);\nbuat r = tulis_angka(n);\nubah r = tulis(" ");\nubah r = tulis(w);\nubah r = baris_baru();\nubah i = i + 1;\n:tutup:\n'"$Z"
coba kepanjangan 'abcdefghijklmnop\n9\n' 'abcdefg|9|' "$A"'buat w = larik(1);\nbuat n = baca_baris(w, 999);\nbuat r = tulis(w);\nubah r = baris_baru();\n:cetak: baca_angka();\n'"$Z"
coba di-dalam   ''            'ya'                 'program "P":\n#masukan <layar>\n#masukan <layar>\nbuat r = tulis("ya");\n'"$Z"
coba nama-dobel ''            'eror di baris 3: kocak, nama fungsinya udah dipake wok (cek juga bawaan <layar>), ganti nama|' "$A"':fungsi tulis(x):\n:kembalikan: x;\n:tutup:\n'"$Z"
coba tanpa-layar ''           '5|'                 'program "P":\n:fungsi tulis(x):\n:kembalikan: x;\n:tutup:\n:cetak: tulis(5);\n'"$Z"
cd ../..; rm -rf $W
echo "UJI LAYAR: $ok OK, $gagal BEDA"
[ $gagal -eq 0 ]
