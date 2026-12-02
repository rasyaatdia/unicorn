#!/bin/bash
# rakit ulang visya dan daftarkan perintahnya: bash alat/pasang-visya.sh
set -e
cd "$(dirname "$0")/.."
mkdir -p build
./bibit/viesya-mini.elf < alat/vie-proyek.un > build/visya.baru
[ "$(head -c 4 build/visya.baru | tail -c 3)" = ELF ] || { cat build/visya.baru; exit 1; }
chmod +x build/visya.baru; mv build/visya.baru build/visya
if [ -n "$PREFIX" ] && [ -d "$PREFIX/bin" ]; then
  ln -sf "$PWD/build/visya" "$PREFIX/bin/visya"; echo "perintah visya siap dipakai"
else
  echo "visya ada di $PWD/build/visya"
fi
