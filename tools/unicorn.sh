#!/data/data/com.termux/files/usr/bin/bash
# Unicorn 26 — SIMULASI kompilasi (ungu x pink) buat Termux
#
# Cara pake:
#   unicorn                   bangun proyek sesuai manifest unicorn.vie
#   unicorn mulai             bikin unicorn.vie sama sumber/utama.un di folder ini
#   unicorn lihat file.un     lihat isi satu file (baca saja, gak bisa diedit)
#   unicorn jalankan file.un  jalanin satu file .un, bukan ngebangun proyek
#   unicorn bantuan           nampilin bantuan lengkap
#
# Kendali kompilasi GAK dipilih lewat argumen, tapi dibaca dari unicorn.vie:
#   proyek "AplikasiSaya" {
#       kompilator {
#           kendali: menengah      // ketat | menengah | penuh
#       }
#   }
#
# Berkas pendukung (satu folder sama unicorn.sh):
#   penampil.awk   nampilin kode buat `lihat`
#   penjalan.awk   penjalan mini buat `jalankan`
#
# PENTING: ini simulasi doang. File .un dibaca & dihitung beneran, tapi
# temuan diagnostiknya diacak dan gak ada artefak yang ditulis.
# (`jalankan` beda: itu beneran ngejalanin kode mini-nya dan nampilin keluarannya.)

set -u
LANGKAH=${LANGKAH:-${TOTAL:-561}}     # jumlah langkah simulasi
JEDA=${JEDA:-${SPEED:-0.03}}          # jeda per bingkai (detik)
BERSIH=${BERSIH:-${CLEAN:-}}          # 1 = paksa tanpa temuan, 0 = paksa ada temuan

# ── palet warna (truecolor) ─────────────────────────────────────
c(){ printf '\033[38;2;%d;%d;%dm' "$1" "$2" "$3"; }
R=$'\033[0m'; B=$'\033[1m'
PURPLE=$(c 170 90 255)
PINK=$(c 255 105 200)
LILAC=$(c 205 170 255)
MAG=$(c 255 70 160)
SOFT=$(c 140 120 175)
EMPTY=$(c 70 50 95)
AMBER=$(c 255 190 120)
RED=$(c 255 85 120)

pendek(){ local p=$1; echo "${p/#$HOME/\~}"; }

# ── lokasi berkas pendukung ─────────────────────────────────────
DIR_UNI=$(cd "$(dirname "$(readlink -f "${BASH_SOURCE[0]}")")" && pwd)

# ── bahan tata letak (dipake semua perintah biar rapi seragam) ──
garis(){ printf '  %s────────────────────────────%s\n' "$EMPTY" "$R"; }
kepala(){   # kepala "judul" ["keterangan"]
  printf '\n  %s%s✦ %s%s' "$PINK" "$B" "$1" "$R"
  [[ -n ${2:-} ]] && printf ' %s· %s%s' "$SOFT" "$2" "$R"
  printf '\n'; garis; echo
}
bagian(){ (( ${BAGIAN_KE:-0} > 0 )) && echo; BAGIAN_KE=$(( ${BAGIAN_KE:-0} + 1 )); printf '  %s%s%s%s\n' "$PURPLE" "$B" "$1" "$R"; }
perintah(){ printf '    %s%s%s\n      %s%s%s\n' "$PINK" "$1" "$R" "$SOFT" "$2" "$R"; }
tombol(){ printf '    %s%-14s%s %s%s%s\n' "$LILAC" "$1" "$R" "$SOFT" "$2" "$R"; }
catat(){ printf '    %s%s%s\n' "$SOFT" "$1" "$R"; }
kode(){ printf '      %s%s%s\n' "$LILAC" "$1" "$R"; }
sukses(){ printf '  %s✔%s %s' "$PINK" "$R" "$1"; [[ -n ${2:-} ]] && printf ' %s%s%s' "$SOFT" "$2" "$R"; echo; }


# eror sebelum proses jalan (manifest / file sumber)
#   kode(gak ditampilin) | judul | lokasi | - | konfigurasi (boleh kosong) | alesannya | saran
galat_awal(){
  local tambah=""
  [[ -n $5 ]] && tambah=" ${SOFT}(setelan: $5)${R}"
  printf '\n  %s%seror%s %s%s%s%s\n' "$RED" "$B" "$R" "$B" "$2" "$R" "$tambah"
  printf '  %s%seror%s %salesannya%s %s%s%s\n' "$RED" "$B" "$R" "$PINK" "$R" "$SOFT" "$6" "$R"
  printf '  %s%seror%s %skarna%s %snongol di %s%s %s· benerin: %s%s\n\n' "$RED" "$B" "$R" "$PINK" "$R" "$LILAC" "$3" "$R" "$SOFT" "$7" "$R"
  exit 2
}

# ── viewer: `unicorn lihat` ─────────────────────────────────────
PESAN=""
ukuran_layar(){
  local s
  s=$(stty size 2>/dev/null </dev/tty)
  BARIS_LAYAR=${s%% *}; KOLOM_LAYAR=${s##* }
  [[ $BARIS_LAYAR =~ ^[0-9]+$ && $BARIS_LAYAR -gt 0 ]] || BARIS_LAYAR=$(tput lines 2>/dev/null || echo 24)
  [[ $KOLOM_LAYAR =~ ^[0-9]+$ && $KOLOM_LAYAR -gt 0 ]] || KOLOM_LAYAR=$(tput cols 2>/dev/null || echo 50)
}

bisa_dibaca(){ [[ ! -s $1 ]] || grep -Iq . "$1" 2>/dev/null; }

salin_file(){
  local f=$1 total=$2
  if command -v termux-clipboard-set >/dev/null 2>&1; then
    if timeout 5 termux-clipboard-set < "$f" >/dev/null 2>&1; then
      PESAN="${PINK}✔ kesalin${R} ${SOFT}$total baris masuk papan klip, tinggal tempel${R}"
    else
      PESAN="${RED}✘ gagal nyalin${R} ${SOFT}buka app Termux:API sekali, terus coba lagi${R}"
    fi
  else
    PESAN="${AMBER}butuh termux-api buat nyalin${R} ${SOFT}ketik: pkg install termux-api, terus pasang app Termux:API${R}"
  fi
}

lihat_file(){
  local f=$1 nama total nw jatah W awal=0 akhir konsum aksi lapor g flag
  local -a RIWAYAT=()
  nama=$(pendek "$f")
  total=$(awk 'END{print NR}' "$f")
  nw=${#total}; (( nw < 2 )) && nw=2
  lapor=$(mktemp "${TMPDIR:-/tmp}/unicorn.XXXXXX") || return 1
  PESAN=""
  while :; do
    ukuran_layar
    flag=0; [[ -n $PESAN ]] && flag=1
    jatah=$(( BARIS_LAYAR - 7 - flag )); (( jatah < 3 )) && jatah=3
    W=$(( KOLOM_LAYAR - nw - 6 )); (( W < 8 )) && W=8
    g=$(printf '%*s' $(( KOLOM_LAYAR - 4 )) ''); g=${g// /─}
    printf '\033[2J\033[H'
    printf '  %s%s✦ lihat%s %s· %s · %d baris · baca saja%s\n' "$PINK" "$B" "$R" "$SOFT" "$nama" "$total" "$R"
    printf '  %s%s%s\n' "$EMPTY" "$g" "$R"
    if (( total == 0 )); then
      printf '  %s(file kosong, belum ada isinya)%s\n' "$SOFT" "$R"; echo 0 > "$lapor"
    else
      tail -n +$(( awal + 1 )) "$f" | awk -f "$DIR_UNI/penampil.awk" \
        -v W="$W" -v jatah="$jatah" -v mulai=$(( awal + 1 )) -v nw="$nw" -v lapor="$lapor" \
        -v GUT="$SOFT" -v KOM="$SOFT" -v STR="$PINK" -v KEY="$PURPLE$B" -v NUM="$AMBER" -v R="$R"
    fi
    konsum=$(<"$lapor"); akhir=$(( awal + konsum ))
    printf '  %s%s%s\n' "$EMPTY" "$g" "$R"
    printf '  %sbaris %d–%d dari %d%s\n' "$SOFT" $(( total == 0 ? 0 : awal + 1 )) "$akhir" "$total" "$R"
    printf '  %s%-9s%s  %-9s  %s%-9s%s  %s\n' "$PINK" "e + enter" "$R" "kembali" "$PINK" "c + enter" "$R" "salin semua"
    printf '  %s%-9s%s  %-9s  %s%-9s%s  %s\n' "$PINK" "enter" "$R" "lanjut" "$PINK" "b + enter" "$R" "mundur"
    [[ -n $PESAN ]] && printf '  %s\n' "$PESAN"
    printf '  %s›%s ' "$PURPLE" "$R"
    read -r aksi || aksi=e
    aksi=${aksi//[[:space:]]/}; PESAN=""
    case ${aksi,,} in
      e) break ;;
      c) salin_file "$f" "$total" ;;
      b) if (( ${#RIWAYAT[@]} > 0 )); then awal=${RIWAYAT[-1]}; unset 'RIWAYAT[-1]'
         else PESAN="${SOFT}udah di awal${R}"; fi ;;
      "") if (( akhir >= total )); then PESAN="${SOFT}udah di ujung · e + enter buat kembali${R}"
          else RIWAYAT+=("$awal"); awal=$akhir; fi ;;
      *) PESAN="${AMBER}\"$aksi\" gak dikenal${R} ${SOFT}pakai e, c, b, atau enter${R}" ;;
    esac
  done
  rm -f "$lapor"
}

# ── penjalan: `unicorn jalankan file.un` ────────────────────────
jalankan_file(){
  local f=$1 out err rc t0 t1 l n_out n_lewat n_stmt baris judul kenapa saran ms
  out=$(mktemp "${TMPDIR:-/tmp}/unicorn.XXXXXX") || return 1
  err=$(mktemp "${TMPDIR:-/tmp}/unicorn.XXXXXX") || return 1
  t0=${EPOCHREALTIME:-}
  awk -f "$DIR_UNI/penjalan.awk" "$f" >"$out" 2>"$err"; rc=$?
  t1=${EPOCHREALTIME:-}
  if (( rc != 0 )); then
    IFS=$'\001' read -r _ baris judul kenapa saran < "$err"
    rm -f "$out" "$err"
    galat_awal "x" "${judul:-penjalan error gak jelas}" "$(pendek "$f") baris ${baris:-?}" "" "" "${kenapa:-penjalan berhenti tanpa penjelasan}" "${saran:-cek isi file-nya}"
  fi
  IFS=$'\001' read -r _ n_out n_lewat n_stmt < "$err"
  kepala "jalankan" "$(pendek "$f")"
  if (( n_out == 0 )); then
    printf '  %s(gak ada keluaran, pake cetak(...) biar ada yang nongol)%s\n' "$SOFT" "$R"
  else
    while IFS= read -r l || [[ -n $l ]]; do
      printf '  %s│%s %s\n' "$PURPLE" "$R" "$l"
    done < "$out"
  fi
  echo; garis
  ms=""
  if [[ -n $t0 && -n $t1 ]]; then ms=" · $(( (${t1/./} - ${t0/./}) / 1000 )) ms"; fi
  printf '  %s%s✔ kelar gokil%s %s· %d baris keluaran%s%s\n' "$PINK" "$B" "$R" "$SOFT" "$n_out" "$ms" "$R"
  if (( n_lewat > 0 )); then
    printf '  %s%d fungsi lain dilewatin, mode jalankan cuma ngejalanin utama()%s\n' "$SOFT" "$n_lewat" "$R"
  fi
  echo
  rm -f "$out" "$err"
}

# ── perintah ────────────────────────────────────────────────────
case ${1:-} in
  "") ;;
  mulai)
    [[ -f unicorn.vie ]] && galat_awal "x" "unicorn.vie udah ada bjir" "$(pendek "$PWD/unicorn.vie")" "" "" \
      "manifest lama gak bakal ditimpa biar settingan kamu gak ilang" \
      "edit file yang udah ada, atau hapus dulu kalo emang mau mulai dari nol"
    nama=$(basename "$PWD")
    kepala "mulai" "bikin proyek baru"
    cat > unicorn.vie <<EOV
// manifest proyek Unicorn 26
//
// kendali:
//   menengah  ngoding biasa      — warning lolos, memori bocor & bug = eror
//   ketat     cek kualitas kode  — semua warning dianggep eror
//   penuh     simulasi/uji doang — semua temuan dicuekin, JANGAN buat rilis

proyek "$nama" {
    kompilator {
        kendali: menengah
    }
}
EOV
    sukses "unicorn.vie udah jadi" "(kendali: menengah)"
    if [[ -z $(find . -type f -name '*.un' -not -path '*/.*' 2>/dev/null | head -n1) ]]; then
      mkdir -p sumber
      cat > sumber/utama.un <<'EOU'
// utama.un — titik masuk program, mulai dari sini

fungsi utama() {
    misal nama = "Unicorn"
    cetak("Halo dari " + nama)
}
EOU
      sukses "sumber/utama.un udah jadi"
    fi
    printf '\n  %sgas ketik%s %sunicorn%s %sbuat mulai ngebangun%s\n\n' "$SOFT" "$R" "$PINK" "$R" "$SOFT" "$R"
    exit 0 ;;
  lihat)
    [[ -n ${2:-} ]] || galat_awal "x" "file yang mau dilihat belum disebut" "unicorn lihat" "" "" \
      "perintah lihat butuh satu file buat ditampilin isinya" \
      "ketik kayak gini: lihat anjai.un"
    [[ -d $2 ]] && galat_awal "x" "\"$2\" itu folder, bukan file" "$(pendek "$2")" "" "" \
      "perintah lihat cuma nampilin isi satu file" \
      "sebut nama filenya, contoh: lihat $2/utama.un"
    [[ -f $2 ]] || galat_awal "x" "file \"$2\" gak ketemu bjir" "$(pendek "$PWD")" "" "" \
      "gak ada file dengan nama itu di folder ini" \
      "cek ejaannya, atau coba pakai lokasi lengkap file-nya"
    bisa_dibaca "$2" || galat_awal "x" "$(basename "$2") bukan file teks" "$(pendek "$2")" "" "" \
      "isinya biner, kalau ditampilin cuma jadi karakter acak" \
      "pilih file teks kayak .un atau .vie"
    lihat_file "$2"
    printf '\033[2J\033[H'
    printf '\n  %s✔%s %skelar melihat%s\n\n' "$PINK" "$R" "$SOFT" "$R"
    exit 0 ;;
  jalankan)
    [[ -n ${2:-} ]] || galat_awal "x" "file yang mau dijalanin belum disebut" "unicorn jalankan" "" "" \
      "mode jalankan butuh satu file .un buat dieksekusi" \
      "ketik kayak gini: jalankan anjai.un"
    [[ -f $2 ]] || galat_awal "x" "file \"$2\" gak ketemu bjir" "$(pendek "$PWD")" "" "" \
      "gak ada file dengan nama itu di folder ini" \
      "cek ejaannya, atau cek isi folder pakai: ls"
    [[ $2 == *.un ]] || galat_awal "x" "$(basename "$2") bukan file .un" "$(pendek "$2")" "" "" \
      "mode jalankan cuma ngerti file sumber Unicorn yang berekstensi .un" \
      "ganti ekstensinya jadi .un, atau pilih file lain"
    jalankan_file "$2"
    exit 0 ;;
  bantuan|-h|--help)
    kepala "Unicorn 26" "bantuan"
    daftar_perintah(){ printf '  %s%-18s%s %s%s%s\n' "$PINK" "$1" "$R" "$SOFT" "$2" "$R"; }
    daftar_perintah "unicorn"            "bangun proyek dari unicorn.vie"
    daftar_perintah "bantuan"            "lihat daftar ini"
    daftar_perintah "lihat file.un"      "lihat isi file, baca saja"
    daftar_perintah "jalankan file.un"   "jalankan satu file .un"
    echo
    printf '  %sboleh ditulis tanpa awalan unicorn%s\n' "$SOFT" "$R"
    printf '  %sproyek baru: unicorn mulai%s\n\n' "$SOFT" "$R"
    exit 0 ;;
  *)
    galat_awal "x" "perintah \"$1\" gak dikenal anjir" "unicorn $*" "" "" \
      "perintah yang ada: unicorn, bantuan, lihat, jalankan (plus mulai buat proyek baru)" \
      "ketik 'bantuan' buat lihat daftarnya" ;;
esac

# ── 1. nyari manifest ───────────────────────────────────────────
VIE=""
dir=$PWD
while :; do
  if [[ -f $dir/unicorn.vie ]]; then VIE=$dir/unicorn.vie; break; fi
  [[ $dir == / || -z $dir ]] && break
  dir=$(dirname "$dir")
done
[[ -z $VIE ]] && galat_awal "x" "unicorn.vie gak ketemu, bjir" "$(pendek "$PWD")" "" "" \
  "tiap proyek Unicorn 26 wajib punya manifest unicorn.vie di folder akarnya; tanpa itu gak ada yang bisa dibangun" \
  "jalanin 'unicorn mulai' di akar proyek buat bikin manifest baru"
AKAR=$(dirname "$VIE")
VIE_PENDEK=$(pendek "$VIE")

# ── 2–3. baca & validasi manifest ───────────────────────────────
HASIL=$(awk '
function galat(kode, baris, konf, judul, kenapa, saran) {
  printf "GALAT|%s|%s|%s|%s|%s|%s\n", kode, baris, konf, judul, kenapa, saran
  rusak = 1; exit
}
{
  t = $0
  sub(/\/\/.*/, "", t)
  gsub(/^[ \t]+|[ \t]+$/, "", t)
  if (t == "") next
  akhir = NR

  if (t ~ /^(project|compiler|control|name|version)([ \t]|:|\{|$)/) {
    split(t, k, /[ \t:{]/)
    padan = (k[1] == "project") ? "proyek" : (k[1] == "compiler") ? "kompilator" : (k[1] == "control") ? "kendali" : (k[1] == "name") ? "nama" : "versi"
    galat("x", NR, k[1], "pake kata inggris, gak boleh bro", \
      "Unicorn 26 tuh wajib bahasa Indonesia, manifest juga ikut", \
      "ganti \x27" k[1] "\x27 jadi \x27" padan "\x27")
  }

  if (t ~ /^proyek([ \t]|$)/) {
    if (dalam != 0) galat("x", NR, "proyek", "blok proyek gak boleh nyempil di dalem blok proyek", \
      "satu manifest cuma buat satu proyek, jangan serakah", "tutup blok sebelumnya pake } atau pisahin ke manifest lain")
    if (t !~ /^proyek[ \t]+"[^"]*"[ \t]*\{$/) galat("x", NR, "proyek", "nulis blok proyek-nya ngaco", \
      "butuh nama proyek di dalem tanda kutip terus kurung kurawal buka", "tulis kayak gini: proyek \"AplikasiSaya\" {")
    nama = t; sub(/^proyek[ \t]+"/, "", nama); sub(/".*$/, "", nama)
    if (nama == "") galat("x", NR, "proyek", "nama proyek kosong, bjir", \
      "nama proyek dipake di laporan sama nama artefak", "isi nama di dalem tanda kutip, contohnya \"AplikasiSaya\"")
    if (ada_proyek) galat("x", NR, "proyek", "blok proyek ditulis dua kali", \
      "satu manifest cuma boleh punya satu blok proyek", "gabungin isinya ke blok proyek yang pertama")
    ada_proyek = 1; dalam = 1; next
  }

  if (t ~ /^kompilator([ \t]|\{|$)/) {
    if (dalam != 1) galat("x", NR, "kompilator", "blok kompilator nyasar", \
      "setelan kompilator cuma jalan di dalem blok proyek", "pindahin blok kompilator ke dalem proyek \"...\" { }")
    if (t !~ /^kompilator[ \t]*\{$/) galat("x", NR, "kompilator", "nulis blok kompilator-nya salah", \
      "kurung kurawal buka harus di baris yang sama", "tulis kayak gini: kompilator {")
    if (ada_kompilator) galat("x", NR, "kompilator", "blok kompilator ditulis dua kali", \
      "setelan yang kepecah bisa saling tabrakan", "gabungin jadi satu blok kompilator")
    ada_kompilator = 1; dalam = 2; next
  }

  if (t ~ /^[A-Za-z_][A-Za-z0-9_]*[ \t]*:/) {
    kunci = t; sub(/[ \t]*:.*$/, "", kunci)
    nilai = t; sub(/^[^:]*:[ \t]*/, "", nilai)
    if (dalam != 2) galat("x", NR, kunci, "setelan nyasar di luar blok kompilator", \
      "\x27" kunci "\x27 cuma dikenal di dalem blok kompilator", "pindahin ke dalem kompilator { }")
    if (kunci != "kendali") galat("x", NR, kunci, "setelan \x27" kunci "\x27 gak dikenal", \
      "setelan asing gak bakal dicuekin diem-diem, biar typo langsung ketahuan", \
      "setelan yang ada di blok kompilator: kendali")
    if (ada_kendali) galat("x", NR, "kendali", "kendali ditulis dua kali", \
      "compiler gak mau nebak kamu maksud yang mana", "sisain satu baris kendali aja")
    if (nilai == "strict" || nilai == "moderate" || nilai == "full") {
      padan = (nilai == "strict") ? "ketat" : (nilai == "moderate") ? "menengah" : "penuh"
      galat("x", NR, "kendali", "nilai kendali pake bahasa inggris, gak boleh", \
        "nilai setelan Unicorn 26 wajib bahasa Indonesia", "ganti \x27" nilai "\x27 jadi \x27" padan "\x27")
    }
    if (nilai != "ketat" && nilai != "menengah" && nilai != "penuh") galat("x", NR, "kendali", \
      (nilai == "" ? "nilai kendali kosong" : "nilai kendali \x27" nilai "\x27 gak dikenal"), \
      "compiler gak bakal diem-diem pake nilai lain; kendali cuma terima ketat, menengah, atau penuh", \
      "pake menengah buat ngoding biasa, ketat buat ngecek kualitas kode")
    ada_kendali = 1; kendali = nilai; baris_kendali = NR; next
  }

  if (t == "}") {
    dalam--
    if (dalam < 0) galat("x", NR, "", "kurung kurawal tutup kelebihan", \
      "ada } yang gak punya pasangan {", "hapus } yang kelebihan")
    next
  }

  if (t ~ /\{$/) {
    blok = t; sub(/[ \t]*\{$/, "", blok)
    galat("x", NR, blok, "blok \x27" blok "\x27 gak dikenal", \
      "blok asing gak dicuekin diem-diem", "blok yang ada: proyek sama kompilator")
  }

  galat("x", NR, "", "barisnya gak kebaca", \
    "tiap baris manifest harus berupa blok, setelan kunci: nilai, atau }", \
    "cek typo, atau jadiin komentar pake //")
}
END {
  if (rusak) exit
  if (!ada_proyek) galat("x", (akhir ? akhir : 1), "proyek", "blok proyek gak ada", \
    "manifest wajib ngejelasin proyeknya", "tambahin: proyek \"AplikasiSaya\" { ... }")
  if (dalam > 0) galat("x", akhir, "", "blok belum ditutup", \
    "ada { yang belum punya pasangan }", "tambahin } di akhir blok")
  if (!ada_kompilator) galat("x", akhir, "kompilator", "blok kompilator gak ada", \
    "tanpa blok kompilator, kendali kompilasi gak bisa ditentuin", "tambahin kompilator { kendali: menengah } di dalem proyek")
  if (!ada_kendali) galat("x", akhir, "kendali", "kendali belum diatur", \
    "compiler gak bakal nebak seberapa ketat harus ngecek kode", "tambahin kendali: menengah di dalem blok kompilator")
  printf "SAH|%s|%s|%s\n", nama, kendali, baris_kendali
}' "$VIE")

if [[ $HASIL == GALAT\|* ]]; then
  IFS='|' read -r _ kode baris konf judul kenapa saran <<< "$HASIL"
  galat_awal "$kode" "$judul" "$VIE_PENDEK baris $baris" "" "$konf" "$kenapa" "$saran"
fi
IFS='|' read -r _ PROYEK KENDALI BARIS_KENDALI <<< "$HASIL"

# ── file sumber .un (wajib) ─────────────────────────────────────
mapfile -t FILES < <(cd "$AKAR" && find . -type f -name '*.un' -not -path '*/.*' 2>/dev/null | sed 's#^\./##' | sort)
if (( ${#FILES[@]} == 0 )); then
  galat_awal "x" "gak ada file sumber .un" "$(pendek "$AKAR")" "" "" \
    "unicorn.vie isinya cuma setelan; yang dikompilasi itu kode di file .un, jadi minimal harus ada satu" \
    "bikin file sumber, contohnya sumber/utama.un"
fi
# baris yang ada kodenya (bukan kosong / komentar) — temuan cuma ditaruh di sini
declare -A BARIS_KODE=()
for f in "${FILES[@]}"; do
  BARIS_KODE[$f]=$(grep -nvE '^[[:space:]]*([{}]|//.*)?[[:space:]]*$' "$AKAR/$f" 2>/dev/null | cut -d: -f1 | tr '\n' ' ')
done

# ── 4. nentuin kendali ──────────────────────────────────────────
case $KENDALI in
  ketat)    DESK="semua warning dianggep eror" ;;
  menengah) DESK="warning lolos, memori bocor & bug = eror" ;;
  penuh)    DESK="semua temuan dicuekin, jangan buat rilis ya" ;;
esac

TAHAP=(
  "nyiapin jalur dinamis"
  "ngecek kompilator benih"
  "mindai penganalisis leksikal"
  "ngecek pengurai"
  "nganalisis semantik"
  "bikin representasi antara"
  "ngoptimalin kode"
  "kompilasi mandiri"
  "nautin biner unicorn"
)

# ── katalog temuan simulasi: judul|alesannya|saran ──────────────
PERINGATAN_DB=(
  "variabel gak kepake|nilainya gak pernah dibaca, biasanya tanda ada logika yang kelupaan|hapus variabelnya, atau kasih awalan _ kalo emang sengaja"
  "konversi nyempitin diem-diem|angka gede bisa kepotong tanpa kabar-kabar|pake konversi eksplisit, atau gedein tipe tujuannya"
  "kode gak pernah kejalan|kode mati bikin orang ngira baris ini masih jalan|hapus barisnya atau pindahin sebelum 'kembalikan'"
  "nilai balik dicuekin|kalo pemanggilannya gagal, gak ada yang tau|simpen nilai baliknya terus dicek"
  "banding angka bertanda sama gak bertanda|angka negatif bisa berubah jadi angka raksasa pas dibandingin|samain tipe kedua sisi perbandingan"
)
BOCOR_DB=(
  "memori bocor|memori yang dialokasiin gak pernah dibebasin; kalo di dalem perulangan, lama-lama memori abis|bebasin memori di semua jalur keluar fungsi"
  "bocor di jalur eror|jalur eror jarang dites, makanya bocor ini sering lolos sampe rilis|bebasin resource sebelum balik dari jalur eror"
  "file gak pernah ditutup|jumlah deskriptor file ada batasnya; kalo abis, program gak bisa buka file lagi|tutup file kalo udah selesai dipake"
)
BUG_DB=(
  "akses di luar batas larik|nulis di luar larik ngerusak data di sebelahnya tanpa tanda apa pun|cek batas indeks sebelum akses"
  "nunjuk pointer kosong|baca lewat penunjuk kosong langsung bikin program mogok|cek penunjuk gak kosong sebelum dipake"
  "dipake setelah dibebasin|memori itu udah bukan punya kamu; isinya bisa udah ketimpa data lain|pindahin pembebasan ke setelah pemakaian terakhir"
  "dibagi nol|bagi bilangan bulat sama nol bikin program langsung berhenti|tangani pembagi nol dulu"
)

# ── tata letak (ngikutin ukuran terminal) ───────────────────────
ambil_kolom(){
  local c=""
  c=$(stty size 2>/dev/null </dev/tty | awk '{print $2}')
  [[ -z $c || $c -le 0 ]] && c=$(tput cols 2>/dev/null)
  [[ -z $c || $c -le 0 ]] && c=${COLUMNS:-40}
  echo "$c"
}
atur_tata(){
  KOLOM=$(ambil_kolom)
  local tetap=$(( ${#LANGKAH} * 2 + 3 + 1 + 1 + 1 + 5 ))
  local ruang=$(( KOLOM - tetap - 1 ))
  LBL=$(( ruang * 45 / 100 ))
  (( LBL > 22 )) && LBL=22
  (( LBL < 6 ))  && LBL=6
  BAR=$(( ruang - LBL ))
  (( BAR > 40 )) && BAR=40
  (( BAR < 4 ))  && BAR=4
}
atur_tata
trap 'atur_tata; printf "\r\033[2K"' WINCH

# ── kebersihan terminal ─────────────────────────────────────────
printf '\033[?25l'
SEKARANG=0
saat_batal(){
  printf '\r\033[2K%s%s✘ dibatalin%s %spas langkah %d/%d%s\n' "$MAG" "$B" "$R" "$SOFT" "$SEKARANG" "$LANGKAH" "$R"
  printf '\033[?25h'
  exit 130
}
trap saat_batal INT
trap 'printf "\033[?25h"' EXIT

# ── fungsi bantu ────────────────────────────────────────────────
log(){ printf '\r\033[2K%s\n' "$*"; }
hapus_bar(){ printf '\r\033[2K'; }

gambar(){
  local step=$1 label=$2
  local pct=$(( step * 100 / LANGKAH ))
  local isi=$(( step * BAR / LANGKAH ))
  local bar="" i r g b
  for (( i = 0; i < BAR; i++ )); do
    if (( i < isi )); then
      r=$(( 170 + 85 * i / BAR ))
      g=$((  90 + 15 * i / BAR ))
      b=$(( 255 - 55 * i / BAR ))
      bar+=$'\033[38;2;'"$r;$g;$b"'m━'
    elif (( i == isi )); then
      bar+="${MAG}╸"
    else
      bar+="${EMPTY}─"
    fi
  done
  (( ${#label} > LBL )) && label="${label:0:LBL-2}.."
  printf '\r\033[2K%s%s[%d/%d]%s %s%-*s%s %s%s %s%s%3d %%%s' \
    "$PURPLE" "$B" "$step" "$LANGKAH" "$R" \
    "$LILAC" "$LBL" "$label" "$R" \
    "$bar" "$R" \
    "$PINK" "$B" "$pct" "$R"
}

tugas(){
  local pesan=$1 tambahan=${2:-}
  sleep 0.4
  printf '\r\033[2K  %s[unicorn]%s %s %s✔%s %s%s%s\n' "$PURPLE" "$R" "$pesan" "$PINK" "$R" "$SOFT" "$tambahan" "$R"
}

format_waktu(){
  local t=$1
  if (( t >= 60 )); then echo "$(( t / 60 )) menit $(( t % 60 )) detik"
  else echo "$t detik"; fi
}

# penjelasan temuan (lokasi diambil dari file .un beneran)
#   format: eror [penjelasan] / eror [alesannya] / eror [karna]
jelaskan(){
  local warna=$1 label=$2 rec=$3 f=$4 baris=$5 tambahan=${6:-}
  local judul kenapa saran
  IFS='|' read -r judul kenapa saran <<< "$rec"
  log ""
  log "    ${warna}${B}${label}${R} ${B}${judul}${R}${tambahan}"
  log "    ${warna}${B}${label}${R} ${PINK}alesannya${R} ${SOFT}${kenapa}${R}"
  log "    ${warna}${B}${label}${R} ${PINK}karna${R} ${LILAC}nongol di ${f} baris ${baris}${R} ${SOFT}· benerin: ${saran}${R}"
  log ""
}

# ── pembuka ──────────────────────────────────────────────────────
ARSITEKTUR=$(uname -m 2>/dev/null || echo "?")
printf '\n  %s%s[kompilasi %s]%s %s%sUnicorn 26%s %s· simulasi%s\n' "$MAG" "$B" "$KENDALI" "$R" "$PINK" "$B" "$R" "$SOFT" "$R"
printf '  %s────────────────────────────%s\n\n' "$EMPTY" "$R"

info(){ printf '  %s[unicorn]%s %s%-12s%s %s\n' "$PURPLE" "$R" "$SOFT" "$1" "$R" "$2"; }
info "proyek"      "${PINK}${B}${PROYEK}${R}"
info "manifest"    "${LILAC}${VIE_PENDEK}${R} ${PINK}✔ aman${R}"
info "kendali"     "${PINK}${B}${KENDALI}${R} ${SOFT}(${DESK})${R}"
info "file sumber" "${LILAC}${#FILES[@]} file .un${R}"
tugas "ngecek lingkungan" "$ARSITEKTUR · $(uname -s 2>/dev/null)"

memkb=$(awk '/MemAvailable/ {print $2}' /proc/meminfo 2>/dev/null)
if [[ -n ${memkb:-} ]]; then memteks="$(( memkb / 1024 )) MiB nganggur"; else memteks="aman"; fi
tugas "ngecek memori" "$memteks"
PAKET=$(( 12 + RANDOM % 30 ))
tugas "narik paket anjai" "$PAKET paket"
tugas "nyiapin jalur dinamis" "${#TAHAP[@]} tahap"
echo

# ── catatan buat ringkasan ──────────────────────────────────────
declare -A TERLIHAT=() JML_MODUL=()
N_KOMPIL=0; N_UBAH=0; N_OPTIM=0
DAFTAR_GALAT=(); DAFTAR_PERINGATAN=(); DAFTAR_ABAI=()
BERHENTI=-1
BERSIH=${BERSIH:-$(( RANDOM % 100 < 30 ? 1 : 0 ))}

laporkan(){
  local jenis=$1 f=$2 rec baris judul
  case $jenis in
    peringatan) rec=${PERINGATAN_DB[RANDOM % ${#PERINGATAN_DB[@]}]} ;;
    bocor)      rec=${BOCOR_DB[RANDOM % ${#BOCOR_DB[@]}]} ;;
    bug)        rec=${BUG_DB[RANDOM % ${#BUG_DB[@]}]} ;;
  esac
  local calon=( ${BARIS_KODE[$f]:-} )
  if (( ${#calon[@]} > 0 )); then baris=${calon[RANDOM % ${#calon[@]}]}; else baris=1; fi
  IFS='|' read -r judul _ <<< "$rec"
  local item="$f baris $baris|$judul"

  case $KENDALI in
    penuh)
      DAFTAR_ABAI+=("$item")
      log "    ${SOFT}[dicuekin] ${judul} · ${f} baris ${baris}${R}"
      ;;
    menengah)
      if [[ $jenis == peringatan ]]; then
        DAFTAR_PERINGATAN+=("$item")
        jelaskan "$AMBER" "warning" "$rec" "$f" "$baris" " ${SOFT}(lolos)${R}"
      else
        DAFTAR_GALAT+=("$item")
        jelaskan "$RED" "eror" "$rec" "$f" "$baris"
      fi
      ;;
    ketat)
      DAFTAR_GALAT+=("$item")
      if [[ $jenis == peringatan ]]; then
        jelaskan "$RED" "eror" "$rec" "$f" "$baris" " ${SOFT}(warning ditolak, kendali ketat)${R}"
      else
        jelaskan "$RED" "eror" "$rec" "$f" "$baris"
      fi
      ;;
  esac
}

# ── 5. jalanin jalur kompilasi (simulasi) ───────────────────────
SECONDS=0
kini=-1
TERAKHIR=$LANGKAH
for (( s = 1; s <= LANGKAH; s++ )); do
  SEKARANG=$s
  p=$(( (s - 1) * ${#TAHAP[@]} / LANGKAH ))
  if (( p != kini )); then
    if (( ${#DAFTAR_GALAT[@]} > 0 )); then
      BERHENTI=$kini; TERAKHIR=$(( s - 1 )); break
    fi
    kini=$p
    log "  ${PINK}${B}✦${R} ${LILAC}tahap $((p + 1))/${#TAHAP[@]}${R} ${B}${TAHAP[p]}${R}"
  fi

  f=${FILES[RANDOM % ${#FILES[@]}]}
  obj=${f##*/}; obj=${obj%.un}.uo
  if (( RANDOM % 100 < 65 )); then
    case $(( RANDOM % 3 )) in
      0) tag="kompil"; N_KOMPIL=$(( N_KOMPIL + 1 )) ;;
      1) tag="ubah  "; N_UBAH=$(( N_UBAH + 1 )) ;;
      *) tag="optim "; N_OPTIM=$(( N_OPTIM + 1 )) ;;
    esac
    if [[ -z ${TERLIHAT[$f]:-} ]]; then
      TERLIHAT[$f]=1
      if [[ $f == */* ]]; then mod=${f%%/*}; else mod="(akar)"; fi
      JML_MODUL[$mod]=$(( ${JML_MODUL[$mod]:-0} + 1 ))
    fi
    log "    ${PINK}[${tag}]${R} ${LILAC}${f}${R} ${SOFT}→${R} ${PURPLE}${B}hasil/${obj}${R}"
  fi

  if (( ! BERSIH )); then
    acak=$(( RANDOM % 1000 ))
    if   (( acak < 8 ));  then laporkan peringatan "$f"
    elif (( acak < 10 )); then laporkan bocor "$f"
    elif (( acak < 12 )); then laporkan bug "$f"
    fi
  fi

  (( s % 10 == 0 )) && atur_tata
  bingkai=$(( 1 + RANDOM % 3 ))
  for (( k = 0; k < bingkai; k++ )); do
    gambar "$s" "${TAHAP[p]}"
    sleep "$JEDA"
  done
done
if (( BERHENTI < 0 && ${#DAFTAR_GALAT[@]} > 0 )); then BERHENTI=$kini; fi

hapus_bar
durasi=$SECONDS

# ── 6. ringkasan ────────────────────────────────────────────────
baris_ringkas(){ printf '  %s%-18s%s %s\n' "$SOFT" "$1" "$R" "$2"; }
daftar(){
  local warna=$1 label=$2; shift 2
  local it lok judul
  for it in "$@"; do
    IFS='|' read -r lok judul <<< "$it"
    printf '  %s·%s %s%s%s %s%s%s\n' "$warna" "$R" "$warna" "$label" "$R" "$LILAC" "$judul" "$R"
    printf '    %s%s%s\n' "$SOFT" "$lok" "$R"
  done
}

GAGAL=0
(( ${#DAFTAR_GALAT[@]} > 0 )) && GAGAL=1
TAHAP_SELESAI=$(( kini + 1 ))

echo
if (( GAGAL )); then
  printf '  %s%s✘ kompilasi gagal bjir%s %sdalam %s%s\n' "$RED" "$B" "$R" "$SOFT" "$(format_waktu "$durasi")" "$R"
  printf '  %sberhenti setelah tahap %d/%d (%s)%s\n\n' "$SOFT" "$TAHAP_SELESAI" "${#TAHAP[@]}" "${TAHAP[BERHENTI]}" "$R"
else
  printf '  %s%s✔ kompilasi kelar, gokil%s %sdalam %s%s\n\n' "$PINK" "$B" "$R" "$SOFT" "$(format_waktu "$durasi")" "$R"
fi

printf '  %s%sringkasan%s\n' "$PURPLE" "$B" "$R"
baris_ringkas "proyek"          "${LILAC}${PROYEK}${R}"
baris_ringkas "kendali"         "${LILAC}${KENDALI}${R} ${SOFT}(unicorn.vie baris ${BARIS_KENDALI})${R}"
baris_ringkas "file .un"        "${LILAC}${#TERLIHAT[@]} dari ${#FILES[@]} file diproses${R}"
baris_ringkas "langkah"         "${LILAC}${TERAKHIR} dari ${LANGKAH}${R}"
baris_ringkas "dikompilasi"     "${LILAC}${N_KOMPIL} kali${R}"
baris_ringkas "diubah ke IR"    "${LILAC}${N_UBAH} kali${R}"
baris_ringkas "dioptimalin"     "${LILAC}${N_OPTIM} kali${R}"
baris_ringkas "tahap"           "${LILAC}${TAHAP_SELESAI} dari ${#TAHAP[@]} kelar${R}"
baris_ringkas "eror"            "${LILAC}${#DAFTAR_GALAT[@]}${R}"
baris_ringkas "warning"         "${LILAC}${#DAFTAR_PERINGATAN[@]}${R}"
(( ${#DAFTAR_ABAI[@]} > 0 )) && baris_ringkas "dicuekin" "${LILAC}${#DAFTAR_ABAI[@]}${R}"
echo

printf '  %s%smodul yang diproses%s\n' "$PURPLE" "$B" "$R"
for m in $(printf '%s\n' "${!JML_MODUL[@]}" | sort); do
  printf '  %s·%s %s%-24s%s %s%d file%s\n' "$PINK" "$R" "$LILAC" "$m" "$R" "$SOFT" "${JML_MODUL[$m]}" "$R"
done
echo

if (( ${#DAFTAR_GALAT[@]} > 0 )); then
  printf '  %s%seror (%d)%s\n' "$RED" "$B" "${#DAFTAR_GALAT[@]}" "$R"
  daftar "$RED" "eror" "${DAFTAR_GALAT[@]}"
  echo
fi
if (( ${#DAFTAR_PERINGATAN[@]} > 0 )); then
  printf '  %s%swarning yang lolos (%d)%s\n' "$AMBER" "$B" "${#DAFTAR_PERINGATAN[@]}" "$R"
  daftar "$AMBER" "warning" "${DAFTAR_PERINGATAN[@]}"
  echo
fi
if (( ${#DAFTAR_ABAI[@]} > 0 )); then
  printf '  %s%stemuan yang dicuekin (%d)%s\n' "$SOFT" "$B" "${#DAFTAR_ABAI[@]}" "$R"
  daftar "$SOFT" "dicuekin" "${DAFTAR_ABAI[@]}"
  echo
fi
if (( ${#DAFTAR_GALAT[@]} + ${#DAFTAR_PERINGATAN[@]} + ${#DAFTAR_ABAI[@]} == 0 )); then
  printf '  %s%stemuan%s  %skosong, bersih banget%s\n\n' "$PURPLE" "$B" "$R" "$SOFT" "$R"
fi

printf '  %scatetan: ini simulasi doang — file .un dibaca beneran, tapi temuannya diacak%s\n' "$SOFT" "$R"
if (( GAGAL )); then
  printf '  %sartefak%s  %sgak dibikin%s %s— benerin eror di atas terus jalanin lagi%s\n\n' "$SOFT" "$R" "$RED" "$R" "$SOFT" "$R"
  exit 1
else
  printf '  %sartefak%s  %s%shasil/%s%s %s(simulasi, gak ada file yang ditulis)%s\n\n' "$SOFT" "$R" "$PURPLE" "$B" "$PROYEK" "$R" "$SOFT" "$R"
fi
