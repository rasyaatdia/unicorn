#!/data/data/com.termux/files/usr/bin/bash
set -Eeuo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
[ -n "${PREFIX:-}" ] && [ -d "$PREFIX/bin" ] || {
  echo "Jalankan dari Termux. PREFIX/bin tidak ditemukan." >&2
  exit 1
}
LINK="$PREFIX/bin/visya"
EXPECTED="$ROOT/build/visya"

if [ -L "$LINK" ] && [ "$(readlink "$LINK")" = "$EXPECTED" ]; then
  rm "$LINK"
  echo "Perintah visya dihapus dari PATH Termux. Source VieUnicorn tetap aman."
else
  echo "Tidak ada symlink visya milik instalasi ini; tidak ada yang dihapus."
fi
