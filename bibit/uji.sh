#!/bin/bash
# pakai: bash bibit/uji.sh <kompiler.elf> <buat|cek|lengkapi>   (jalankan dari folder proyek)
# Tiap program dijalankan di folder kerja sementara yang bersih, berisi salinan tests/fixture/.
# Jadi program yang membaca atau menulis berkas tidak mengotori repo dan tidak bergantung pada sisa uji lain.
C=$1; MODE=$2; D=$(cd "$(dirname "$0")" && pwd)
FIX=$D/../tests/fixture
[ -d "$FIX" ] || { echo "galat: folder fixture tidak ada: $FIX"; exit 2; }
T=$(mktemp -d)
gagal=0; n=0
for f in tests/kasus/*-mini-*.un; do
  nm=$(basename "$f" .un)
  "$C" < "$f" > "$T/prog"
  if head -c 4 "$T/prog" | grep -q ELF; then
    chmod +x "$T/prog"
    K=$(mktemp -d); cp -r "$FIX"/. "$K"/
    { echo "[jalan]"; ( cd "$K" && "$T/prog" < "$D/masuk.txt" 2>&1 ); echo "[kode $?]"; } > "$T/hasil"
    rm -rf "$K"
  else
    { echo "[galat kompilasi]"; cat "$T/prog"; } > "$T/hasil"
  fi
  if [ "$MODE" = buat ] || { [ "$MODE" = lengkapi ] && [ ! -f "$D/emas/$nm.txt" ]; }; then
    cp "$T/hasil" "$D/emas/$nm.txt"
  elif cmp -s "$T/hasil" "$D/emas/$nm.txt"; then
    n=$((n+1))
  else
    gagal=$((gagal+1)); echo "BEDA $nm"
  fi
done
[ "$MODE" = cek ] && echo "UJI EMAS: $n OK, $gagal BEDA"
rm -rf "$T"
[ "$gagal" -eq 0 ]
