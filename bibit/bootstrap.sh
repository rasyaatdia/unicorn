#!/bin/bash
# Rantai bangun tanpa Rust dan tanpa Python: hanya bibit + perintah dasar shell.
set -e
B=bibit/viesya-mini.elf
S=bibit/sumber.un
# Hasil perantara (gen1, gen2) ditulis ke folder sementara, atau ke $HASIL kalau diisi.
W=${HASIL:-$(mktemp -d)}
[ -n "$HASIL" ] || trap 'rm -rf "$W"' EXIT
./$B < $S > $W/gen1.elf; chmod +x $W/gen1.elf
$W/gen1.elf < $S > $W/gen2.elf; chmod +x $W/gen2.elf
cmp $W/gen1.elf $W/gen2.elf || exit 1; echo "TITIK TETAP: gen1 == gen2 ($(wc -c < $W/gen2.elf) byte)"
cmp $W/gen2.elf $B || exit 1; echo "BIBIT SAMA DENGAN HASIL (rantai tertutup)"
bash bibit/uji.sh $W/gen2.elf cek
