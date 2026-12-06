#!/data/data/com.termux/files/usr/bin/bash
# Pemasang Unicorn 26 — nyalin simulator ke Termux terus nambahin perintah `unicorn`
set -e
P=$'\033[38;2;170;90;255m'; K=$'\033[38;2;255;105;200m'; S=$'\033[38;2;140;120;175m'; R=$'\033[0m'

ASAL="$(cd "$(dirname "$0")" && pwd)"
TUJUAN="$HOME/simulasi-kompilasi-unicorn"
BIN="${PREFIX:-/data/data/com.termux/files/usr}/bin"
BERKAS=(unicorn.sh pasang.sh PANDUAN.md penampil.awk penjalan.awk)

printf '\n  %s✦ pasang Unicorn 26%s\n  %s────────────────────────────%s\n\n' "$K" "$R" "$S" "$R"
printf '  %s[unicorn]%s masang ke %s%s%s\n' "$P" "$R" "$K" "$TUJUAN" "$R"
mkdir -p "$TUJUAN"
if [ "$ASAL" != "$TUJUAN" ]; then
  for b in "${BERKAS[@]}"; do cp -f "$ASAL/$b" "$TUJUAN/"; done
fi
chmod +x "$TUJUAN/unicorn.sh" "$TUJUAN/pasang.sh"

cat > "$BIN/unicorn" <<EOW
#!/data/data/com.termux/files/usr/bin/bash
exec bash "$TUJUAN/unicorn.sh" "\$@"
EOW
chmod +x "$BIN/unicorn"

# perintah pendek tanpa awalan: lihat, jalankan, bantuan
for PERINTAH in lihat jalankan bantuan; do
  cat > "$BIN/$PERINTAH" <<EOW
#!/data/data/com.termux/files/usr/bin/bash
exec bash "$TUJUAN/unicorn.sh" $PERINTAH "\$@"
EOW
  chmod +x "$BIN/$PERINTAH"
done

# fitur salin di 'unicorn lihat' butuh termux-api (gagal pasang gak apa-apa)
if ! command -v termux-clipboard-set >/dev/null 2>&1; then
  printf '  %s[unicorn]%s narik termux-api buat fitur salin...\n' "$P" "$R"
  if pkg install -y termux-api >/dev/null 2>&1; then
    printf '  %s[unicorn]%s termux-api masuk %s✔%s %s(app Termux:API juga harus kepasang)%s\n' "$P" "$R" "$K" "$R" "$S" "$R"
  else
    printf '  %s[unicorn]%s termux-api gak kepasang %s(opsional, cuma buat c + enter)%s\n' "$P" "$R" "$S" "$R"
  fi
fi

printf '\n  %s✔ kelar%s %sgas ketik:%s %sbantuan%s\n\n' "$K" "$R" "$S" "$R" "$K" "$R"
