#!/data/data/com.termux/files/usr/bin/bash
set -Eeuo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
SEED="$ROOT/bibit/viesya-mini.elf"
read -r EXPECTED _ < "$ROOT/bibit/viesya-mini.sha256"

fail() {
  printf 'GAGAL: %s\n' "$*" >&2
  exit 1
}

[ "$(uname -m)" = "aarch64" ] || fail "VieUnicorn saat ini membutuhkan Android ARM64 (aarch64)."
[ -n "${PREFIX:-}" ] && [ -d "$PREFIX/bin" ] || fail "Jalankan installer ini dari Termux resmi. PREFIX/bin tidak ditemukan."
[ -f "$SEED" ] || fail "Compiler inti tidak ditemukan: $SEED"
command -v sha256sum >/dev/null 2>&1 || fail "Paket coreutils belum tersedia. Jalankan: pkg install coreutils"

ACTUAL="$(sha256sum "$SEED")"
ACTUAL="${ACTUAL%% *}"
[ "$ACTUAL" = "$EXPECTED" ] || fail "Hash compiler inti tidak cocok. File mungkin rusak atau berubah."

chmod 755 "$SEED"
printf '\n[1/2] Merakit perintah visya dari source VieUnicorn...\n'
bash "$ROOT/alat/pasang-visya.sh"

[ -x "$ROOT/build/visya" ] || fail "Biner visya tidak berhasil dibuat."
[ "$(head -c 4 "$ROOT/build/visya" | od -An -tx1 | tr -d ' \n')" = "7f454c46" ] || fail "Hasil build bukan file ELF yang valid."

printf '\n[2/2] Memeriksa perintah...\n'
"$PREFIX/bin/visya" bantuan >/dev/null 2>&1 || fail "Perintah visya belum dapat dijalankan."

printf '\nVieUnicorn siap digunakan.\n'
printf 'Coba: visya bantuan\n'
printf 'Contoh: visya jalankan %s/contoh/00-hello.un\n\n' "$ROOT"
