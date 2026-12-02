#!/bin/bash
# Verifikasi artefak VieUnicorn. Pakai: bash alat/verifikasi.sh [--kunci]
# --kunci menyimpan hash bibit saat ini ke bibit/viesya-mini.sha256.
# Keluar 0 hanya jika SEMUA pemeriksaan lolos. Laporan: build/laporan/verifikasi-terakhir.txt
R=$(cd "$(dirname "$0")/.." && pwd) || exit 2
cd "$R" || exit 2
SEED=bibit/viesya-mini.elf
HASH=bibit/viesya-mini.sha256
LAPOR=build/laporan/verifikasi-terakhir.txt
mkdir -p build/laporan build/hasil-uji
gagal=0
cek() {
  if [ "$1" -eq 0 ]; then echo "LOLOS  $2"; else echo "GAGAL  $2"; gagal=$((gagal+1)); fi
  if [ -n "$3" ]; then echo "         $3"; fi
}
{
echo "VERIFIKASI ARTEFAK VieUnicorn  ($(date '+%F %T'))"
echo "folder: $R"
echo
if [ "$1" = "--kunci" ] && [ -f "$SEED" ]; then
  sha256sum "$SEED" | cut -d' ' -f1 > "$HASH"; echo "(hash bibit dikunci ke $HASH)"
fi

[ -x "$SEED" ]; r=$?
cek $r "bibit ada dan bisa dijalankan" "$SEED ($(wc -c < "$SEED" 2>/dev/null) byte)"

magic=$(head -c 4 "$SEED" | od -An -tx1 | tr -d ' \n')
tipe=$(od -An -tu2 -j16 -N2 "$SEED" | tr -d ' ')
mesin=$(od -An -tu2 -j18 -N2 "$SEED" | tr -d ' ')
phnum=$(od -An -tu2 -j56 -N2 "$SEED" | tr -d ' ')
ptipe=$(od -An -tu4 -j64 -N4 "$SEED" | tr -d ' ')
[ "$magic" = 7f454c46 ] && [ "$tipe" = 2 ] && [ "$mesin" = 183 ] && [ "$phnum" = 1 ] && [ "$ptipe" = 1 ]; r=$?
cek $r "bibit berformat ELF ARM64 statis (satu segmen PT_LOAD, tanpa penaut dinamis)" "magic=$magic tipe=$tipe mesin=$mesin phnum=$phnum p_type=$ptipe"

if [ -f "$HASH" ]; then
  ha=$(sha256sum "$SEED" | cut -d' ' -f1); hk=$(cut -d' ' -f1 "$HASH")
  [ "$ha" = "$hk" ]; r=$?
  cek $r "hash bibit sama dengan hash terkunci" "sekarang=$ha terkunci=$hk"
else
  cek 1 "hash bibit terkunci" "belum ada $HASH (jalankan: bash alat/verifikasi.sh --kunci)"
fi

[ -f tests/fixture/uji.txt ]; r=$?
cek $r "fixture tests/fixture/uji.txt ada (dibaca tes 100, 105 dan 106 di folder kerja sementara)" "$(wc -c < tests/fixture/uji.txt 2>/dev/null) byte"
belum=""
for f in bibit/viesya-mini.elf bibit/viesya-mini.sha256 bibit/sumber.un bibit/bootstrap.sh bibit/uji.sh bibit/masuk.txt tests/fixture/uji.txt alat/verifikasi.sh alat/rapikan.un alat/vie-proyek.un tests/uji-proyek.sh contoh-proyek/unicorn.vie alat/vie-cat.un tests/uji-cat.sh alat/vie-tulis.un tests/uji-tulis.sh tests/uji-modul.sh tests/fixture/modul-salam/unicorn.vie tests/fixture/modul-salam/salam.unh tests/fixture/modul-salam/salam.un tests/fixture/modul-salam/utama.un; do
  git ls-files --error-unmatch "$f" > /dev/null 2>&1 || belum="$belum $f"
done
[ -z "$belum" ]; r=$?
cek $r "artefak inti dilacak git (clone baru tidak kehilangan apa pun)" "belum dilacak:${belum:- -}"
nd=$(ls bibit/emas/*.txt tests/kasus/*-mini-*.un | wc -l)
nl=$(git ls-files bibit/emas tests/kasus | grep -cE '/emas/.*\.txt$|-mini-.*\.un$')
[ "$nd" = "$nl" ]; r=$?
cek $r "semua berkas emas dan program uji dilacak git" "di disk=$nd terlacak=$nl"
T=$HOME/.verifikasi-bersih
rm -rf "$T"; mkdir -p "$T/bin" "$T/tmp"
for t in bash cmp head grep mktemp dirname basename wc cat cp chmod rm; do ln -sf "$(command -v $t)" "$T/bin/$t"; done
cp -r bibit contoh tests "$T/"
log=build/hasil-uji/bootstrap-bersih.log
mkdir -p "$T/hasil"
( cd "$T" && env -i PATH="$T/bin" TMPDIR="$T/tmp" HASIL="$T/hasil" "$T/bin/bash" bibit/bootstrap.sh ) > "$log" 2>&1
kode=$?
[ $kode -eq 0 ]; r=$?
cek $r "bootstrap di lingkungan bersih keluar dengan kode 0" "kode=$kode (env -i, PATH hanya 12 alat dasar)"
grep -q '^TITIK TETAP: gen1 == gen2' "$log"; r=$?
cek $r "titik tetap: gen1 identik dengan gen2" "$(grep '^TITIK TETAP' "$log" | head -1)"
grep -q '^BIBIT SAMA DENGAN HASIL' "$log"; r=$?
cek $r "rantai tertutup: hasil sama dengan bibit" ""
grep -q 'UJI EMAS: [0-9]* OK, 0 BEDA' "$log"; r=$?
cek $r "semua uji emas lolos" "$(grep -o 'UJI EMAS: [0-9]* OK, [0-9]* BEDA' "$log" | head -1)"

g2=""
for c in "$T/hasil/gen2.elf"; do if [ -f "$c" ]; then g2=$c; fi; done
if [ -n "$g2" ]; then
  cmp -s "$g2" "$SEED"; r=$?
  cek $r "gen2 hasil bootstrap identik byte demi byte dengan bibit" "sha256 gen2=$(sha256sum "$g2" | cut -d' ' -f1)"
else
  cek 1 "gen2 hasil bootstrap ditemukan" "tidak ada gen2.elf di $T"
fi

pola='(^|[^[:alnum:]_])(cargo|rustc|python3?|clang|gcc)([^[:alnum:]_]|$)'
m=$(grep -nE "$pola" bibit/*.sh bibit/sumber.un | grep -vE ':[0-9]+:[[:space:]]*#' | head -5)
[ -z "$m" ]; r=$?
cek $r "skrip bibit dan sumber.un tidak menyebut cargo/rustc/python/clang/gcc" "$m"
m=$(grep -nE 'sistem\( *(220|221|435)' bibit/sumber.un tests/kasus/*.un | head -5)
[ -z "$m" ]; r=$?
cek $r "tidak ada syscall clone/execve (tidak menjalankan program lain)" "$m"
m=$(grep -nE 'utas_lahir *\(' bibit/sumber.un tests/kasus/*.un bibit/pustaka/*/*.un | grep -v '^bibit/pustaka/standar/utas\.un:' | grep -vE ':[0-9]+: *#' | head -5)
[ -z "$m" ]; r=$?
cek $r "utas_lahir (clone) cuma dipakai standar.utas" "$m"
m=$(grep -nE 'sistem\( *(220|221|435)' bibit/pustaka/*/*.un | head -5)
[ -z "$m" ]; r=$?
cek $r "pustaka tidak memanggil syscall clone/execve langsung" "$m"

hilang=""; yatim=""; np=0; ne=0
for f in tests/kasus/*-mini-*.un; do np=$((np+1)); nm=$(basename "$f" .un); if [ ! -f "bibit/emas/$nm.txt" ]; then hilang="$hilang $nm"; fi; done
for e in bibit/emas/*.txt; do ne=$((ne+1)); nm=$(basename "$e" .txt); if [ ! -f "contoh/$nm.un" ]; then yatim="$yatim $nm"; fi; done
[ -z "$hilang" ]; r=$?
cek $r "setiap program uji punya berkas emas" "program=$np emas=$ne hilang:${hilang:- -}"
[ -z "$yatim" ]; r=$?
cek $r "setiap berkas emas punya program" "tanpa program:${yatim:- -}"

if [ -f alat/vie-proyek.un ] && [ -f tests/uji-proyek.sh ]; then
  vp1=build/hasil-uji/vp-1.elf; vp2=build/hasil-uji/vp-2.elf
  "$SEED" < alat/vie-proyek.un > "$vp1"; "$SEED" < alat/vie-proyek.un > "$vp2"
  [ "$(head -c 4 "$vp1" | tail -c 3)" = ELF ]; r=$?
  cek $r "vie-proyek.un dikompilasi bibit menjadi ELF" "$(wc -c < "$vp1") byte"
  cmp -s "$vp1" "$vp2"; r=$?
  cek $r "kompilasi vie-proyek dua kali menghasilkan biner identik" "sha256=$(sha256sum "$vp1" | cut -d' ' -f1)"
  cp "$vp1" build/vie-proyek; chmod +x build/vie-proyek
  hp=$(bash tests/uji-proyek.sh 2>&1)
  echo "$hp" | grep -q 'UJI PROYEK: [0-9]* OK, 0 BEDA$'; r=$?
  cek $r "uji proyek lolos (tests/uji-proyek.sh, butuh sed, jadi di lingkungan normal)" "$(echo "$hp" | grep -E '^(BEDA|UJI PROYEK)' | head -4)"
else
  cek 1 "alat proyek ada (alat/vie-proyek.un dan tests/uji-proyek.sh)" "tidak ditemukan"
fi
for alat in vie-cat vie-tulis; do
  s=alat/$alat.un; u=tests/uji-${alat#vie-}.sh
  if [ -f "$s" ] && [ -f "$u" ]; then
    "$SEED" < "$s" > build/$alat; "$SEED" < "$s" > build/hasil-uji/$alat-2
    [ "$(head -c 4 build/$alat | tail -c 3)" = ELF ]; r=$?
    cek $r "$alat dikompilasi bibit menjadi ELF" "$(wc -c < build/$alat) byte"
    cmp -s build/$alat build/hasil-uji/$alat-2; r=$?
    cek $r "kompilasi $alat dua kali menghasilkan biner identik" ""
    chmod +x build/$alat
    hu=$(bash "$u" 2>&1)
    echo "$hu" | grep -q '^UJI [A-Z]*: [0-9]* OK, 0 BEDA$'; r=$?
    cek $r "uji $alat lolos ($u)" "$(echo "$hu" | grep -E '^(BEDA|UJI)' | head -4)"
  else
    cek 1 "$alat dan ujinya ada" "tidak ditemukan: $s atau $u"
  fi
done
if [ -f tests/uji-modul.sh ]; then
  hm=$(bash tests/uji-modul.sh 2>&1)
  echo "$hm" | grep -q '^UJI MODUL: [0-9]* OK, 0 BEDA$'; r=$?
  cek $r "uji modul dan pustaka standar lolos (tests/uji-modul.sh)" "$(echo "$hm" | grep -E '^(BEDA|UJI)' | head -4)"
else
  cek 1 "tests/uji-modul.sh ada" "tidak ditemukan"
fi
echo
echo "== sidik artefak =="
sha256sum "$SEED" bibit/sumber.un
echo "sumber.un: $(wc -l < bibit/sumber.un) baris, $(wc -c < bibit/sumber.un) byte"
echo
if [ $gagal -eq 0 ]; then echo "HASIL: SEMUA LOLOS"; else echo "HASIL: $gagal PEMERIKSAAN GAGAL"; fi
} > "$LAPOR" 2>&1
cat "$LAPOR"
[ $gagal -eq 0 ]
