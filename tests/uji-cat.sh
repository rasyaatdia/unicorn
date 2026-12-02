#!/bin/bash
# bash tests/uji-cat.sh   (dari folder VieUnicorn, setelah build/vie-cat ada)
# Uji pembanding: stdout dan kode keluar vie-cat harus sama dengan cat asli, byte demi byte.
V=$PWD/build/vie-cat
W=$(mktemp -d); ok=0; gagal=0
[ -n "$W" ] || { echo "mktemp gagal"; exit 2; }
printf 'baris satu\nbaris dua tanpa newline akhir' > "$W/a.txt"
printf 'halo\n' > "$W/b.txt"
: > "$W/kosong.txt"
cp bibit/viesya-mini.elf "$W/biner.elf"
head -c 70000 bibit/viesya-mini.elf > "$W/biner70k.bin"
printf 'x\0y\0\n' > "$W/nul.bin"
printf 'isi berspasi\n' > "$W/dengan spasi.txt"
printf 'rahasia\n' > "$W/rahasia.txt"; chmod 000 "$W/rahasia.txt"
mkdir "$W/dir"
coba() {  # nama, berkas-masukan, argumen...
  nama=$1; masuk=$2; shift 2
  ( cd "$W" && cat "$@" < "$masuk" > asli.out 2> /dev/null; echo $? > asli.kode )
  ( cd "$W" && "$V" "$@" < "$masuk" > hasil.out 2> hasil.err; echo $? > hasil.kode )
  if cmp -s "$W/asli.out" "$W/hasil.out" && cmp -s "$W/asli.kode" "$W/hasil.kode"; then
    ok=$((ok+1))
  else
    gagal=$((gagal+1)); echo "BEDA $nama (kode asli $(cat "$W/asli.kode"), kode vie-cat $(cat "$W/hasil.kode"))"
  fi
}
coba stdin-teks "$W/a.txt"
coba stdin-kosong "$W/kosong.txt"
coba stdin-biner "$W/biner.elf"
coba satu-berkas /dev/null a.txt
coba dua-berkas /dev/null a.txt b.txt
coba kosong-lalu-teks /dev/null kosong.txt a.txt
coba biner-besar /dev/null biner.elf
coba biner-70k /dev/null biner70k.bin
coba byte-nol /dev/null nul.bin
coba strip-stdin "$W/b.txt" - a.txt
coba strip-tengah "$W/b.txt" a.txt - b.txt
coba hilang /dev/null tidak-ada.txt
coba hilang-tengah /dev/null a.txt tidak-ada.txt b.txt
coba direktori /dev/null dir
coba banyak-argumen /dev/null a.txt b.txt a.txt b.txt a.txt b.txt a.txt b.txt a.txt b.txt a.txt b.txt a.txt b.txt a.txt b.txt a.txt b.txt a.txt b.txt
coba nama-spasi /dev/null "dengan spasi.txt" b.txt
coba izin-ditolak /dev/null rahasia.txt b.txt
a=$(printf 'dari pipa\n' | "$V"; echo "kode $?"); b=$(printf 'dari pipa\n' | cat; echo "kode $?")
if [ "$a" = "$b" ]; then ok=$((ok+1)); else gagal=$((gagal+1)); echo "BEDA pipa-kecil"; fi
head -c 190000 bibit/viesya-mini.elf > "$W/ref.bin"
head -c 190000 bibit/viesya-mini.elf | "$V" > "$W/pipa.out"
if cmp -s "$W/ref.bin" "$W/pipa.out"; then ok=$((ok+1)); else gagal=$((gagal+1)); echo "BEDA pipa-besar"; fi
( cd "$W" && "$V" tidak-ada.txt > /dev/null 2> pesan.err )
if [ "$(head -c 8 "$W/pesan.err")" = "vie-cat:" ]; then ok=$((ok+1)); else gagal=$((gagal+1)); echo "BEDA stderr-awalan: $(cat "$W/pesan.err")"; fi
chmod 600 "$W/rahasia.txt"; rm -rf "$W"
echo "UJI CAT: $ok OK, $gagal BEDA"
[ $gagal -eq 0 ]
