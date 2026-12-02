#!/bin/bash
# bash tests/uji-tulis.sh   (dari folder VieUnicorn, setelah build/vie-tulis ada)
# Isi berkas hasil vie-tulis dibandingkan byte demi byte dengan isi yang dibuat lewat printf atau cat.
R=$PWD
V=$R/build/vie-tulis
W=$(mktemp -d)
[ -n "$W" ] || { echo "mktemp gagal"; exit 2; }
P=$W/proj
ok=0; gagal=0
trap 'chmod -R u+rwx "$W" 2> /dev/null; rm -rf "$W"' EXIT
bersih() { chmod -R u+rwx "$P" 2> /dev/null; rm -rf "$P"; mkdir -p "$P"; }
jalan() { ( cd "$P" && "$V" < "$W/masuk" > "$W/out" 2> "$W/err" ); echo $? > "$W/kode"; }
lulus() { ok=$((ok+1)); }
beda() { gagal=$((gagal+1)); echo "BEDA $*"; }
kode() { if [ "$(cat "$W/kode")" = "$2" ]; then lulus; else beda "$1: kode $(cat "$W/kode"), harusnya $2 :: $(head -c 120 "$W/err")"; fi; }
isi() { if [ -f "$P/$2" ] && cmp -s "$P/$2" "$3"; then lulus; else beda "$1: isi $2 tidak sama"; fi; }
ada_tidak() { if [ ! -e "$P/$2" ]; then lulus; else beda "$1: $2 seharusnya tidak ada"; fi; }
pesan() { if grep -qF -- "$2" "$W/err"; then lulus; else beda "$1: stderr tidak memuat [$2] :: $(head -c 120 "$W/err")"; fi; }
keluar() { if grep -qF -- "$2" "$W/out"; then lulus; else beda "$1: stdout tidak memuat [$2] :: $(head -c 120 "$W/out")"; fi; }
tanpa_sisa() { if ls -A "$P" | grep -qF '.vie-tmp'; then beda "$1: sisa berkas sementara: $(ls -A "$P" | grep -F '.vie-tmp')"; else lulus; fi; }

bersih
printf 'vie::satu.txt\nbuka(\nhalo dunia\nbaris dua\n)tutup\n' > "$W/masuk"
printf 'halo dunia\nbaris dua\n' > "$W/harap"
jalan; kode satu-blok 0; isi satu-blok satu.txt "$W/harap"; keluar satu-blok "ditulis: satu.txt dengan 21 byte, 2 baris"; tanpa_sisa satu-blok

bersih
printf 'vie::a.txt\nbuka(\nsatu\n)tutup\n   \nvie::b.txt\nbuka(\ndua\n)tutup\n' > "$W/masuk"
printf 'satu\n' > "$W/h1"; printf 'dua\n' > "$W/h2"
jalan; kode dua-blok 0; isi dua-blok a.txt "$W/h1"; isi dua-blok b.txt "$W/h2"; tanpa_sisa dua-blok

bersih
cat > "$W/masuk" << 'AKHIR'
vie::mentah.txt
buka(
$HOME `uname` $(id) \n "kutip" 'tunggal' \\ %s %d
  )tutup ini bukan penutup
 )tutup di sini juga bukan
)tutup tambahan
vie::bukan-blok.txt
buka(
)TUTUP
)tutup
AKHIR
cat > "$W/harap" << 'AKHIR'
$HOME `uname` $(id) \n "kutip" 'tunggal' \\ %s %d
  )tutup ini bukan penutup
 )tutup di sini juga bukan
)tutup tambahan
vie::bukan-blok.txt
buka(
)TUTUP
AKHIR
jalan; kode mentah 0; isi mentah mentah.txt "$W/harap"; ada_tidak mentah bukan-blok.txt

bersih
printf 'vie::byte.bin\nbuka(\n\tx\n\xe2\x98\xba\xc3\xa9\na\0b\n)tutup\n' > "$W/masuk"
printf '\tx\n\xe2\x98\xba\xc3\xa9\na\0b\n' > "$W/harap"
jalan; kode byte-mentah 0; isi byte-mentah byte.bin "$W/harap"

bersih
cat > "$W/masuk" << 'AKHIR'
vie::luar.txt
buka(f1
vie::dalam.txt
buka(
isi dalam
)tutup
)tutup f1
AKHIR
cat > "$W/harap" << 'AKHIR'
vie::dalam.txt
buka(
isi dalam
)tutup
AKHIR
jalan; kode tag 0; isi tag luar.txt "$W/harap"; ada_tidak tag dalam.txt

bersih
printf 'vie::kosong.txt\nbuka(\n)tutup\n' > "$W/masuk"; : > "$W/harap"
jalan; kode isi-kosong 0; isi isi-kosong kosong.txt "$W/harap"

bersih
printf 'lama\n' > "$P/ada.txt"; printf 'lama\n' > "$W/h1"; printf 'baru\n' > "$W/h2"; printf 'x\n' > "$W/h3"
printf 'vie::ada.txt\nbuka(\nbaru\n)tutup\n' > "$W/masuk"
jalan; kode tanpa-ganti 1; pesan tanpa-ganti "sudah ada"; isi tanpa-ganti ada.txt "$W/h1"
printf 'vie::ada.txt ganti\nbuka(\nbaru\n)tutup\n' > "$W/masuk"
jalan; kode dengan-ganti 0; isi dengan-ganti ada.txt "$W/h2"; tanpa_sisa dengan-ganti
printf 'vie::belum-ada.txt ganti\nbuka(\nx\n)tutup\n' > "$W/masuk"
jalan; kode ganti-berkas-baru 0; isi ganti-berkas-baru belum-ada.txt "$W/h3"

bersih
printf 'vie::a.txt\nbuka(\nsatu\n)tutup\nvie::b.txt\nbuka(\ndua\n' > "$W/masuk"
jalan; kode terpotong 1; pesan terpotong "belum ditutup"; ada_tidak terpotong a.txt; ada_tidak terpotong b.txt

for j in '../luar.txt' '/tmp/x.txt' '.git/hook' 'a/.git/x' 'a//b.txt' 'dir/' 'a/../b.txt' '..'; do
  bersih; mkdir -p "$P/a" "$P/dir"
  printf 'vie::%s\nbuka(\nx\n)tutup\n' "$j" > "$W/masuk"
  jalan; kode "jalur[$j]" 1; pesan "jalur[$j]" "jalur"
done
if [ -e "$W/luar.txt" ]; then beda "jalur: ../luar.txt menulis di luar folder kerja"; else lulus; fi

bersih
printf 'vie::tak/ada/x.txt\nbuka(\nx\n)tutup\n' > "$W/masuk"
jalan; kode folder-hilang 1; pesan folder-hilang "folder tujuan belum ada"
bersih; printf 'isi\n' > "$P/f"
printf 'vie::f/x.txt\nbuka(\nx\n)tutup\n' > "$W/masuk"
jalan; kode induk-berkas 1; pesan induk-berkas "bukan folder"
bersih; mkdir "$P/d"
printf 'vie::d ganti\nbuka(\nx\n)tutup\n' > "$W/masuk"
jalan; kode tujuan-folder 1; pesan tujuan-folder "itu folder"

bersih
printf 'vie::a.txt\nbuka(\n1\n)tutup\nvie::a.txt\nbuka(\n2\n)tutup\n' > "$W/masuk"
jalan; kode duplikat 1; pesan duplikat "dua kali"; ada_tidak duplikat a.txt
bersih; printf 'halo\n' > "$W/masuk"
jalan; kode di-luar-blok 1; pesan di-luar-blok "di luar blok"
bersih; printf 'vie::a.txt\nisi\n)tutup\n' > "$W/masuk"
jalan; kode tanpa-buka 1; pesan tanpa-buka "harus ada baris buka"
bersih; printf 'vie::a.txt\nbuka(a b\nx\n)tutup a\n' > "$W/masuk"
jalan; kode tag-salah 1; pesan tag-salah "tag"
bersih; printf 'vie::a.txt timpa\nbuka(\nx\n)tutup\n' > "$W/masuk"
jalan; kode kata-salah 1; pesan kata-salah "ganti"
bersih; : > "$W/masuk"
jalan; kode masukan-kosong 1; pesan masukan-kosong "tidak ada blok"
bersih; printf 'vie::a b.txt\nbuka(\nx\n)tutup\n' > "$W/masuk"
jalan; kode jalur-spasi 1; pesan jalur-spasi "ganti"

bersih
printf 'vie::crlf.txt\r\nbuka(\r\nisi\r\n)tutup\r\n' > "$W/masuk"; printf 'isi\r\n' > "$W/harap"
jalan; kode crlf 0; isi crlf crlf.txt "$W/harap"

bersih
head -c 100000 "$R/bibit/viesya-mini.elf" | od -An -tx1 -v > "$W/harap"
{ printf 'vie::besar.txt\nbuka(\n'; cat "$W/harap"; printf ')tutup\n'; } > "$W/masuk"
jalan; kode besar 0; isi besar besar.txt "$W/harap"

bersih
{ printf 'vie::m.txt\nbuka(\n'; head -c 3999975 /dev/zero | tr '\0' 'x'; printf '\n)tutup\n'; } > "$W/masuk"
{ head -c 3999975 /dev/zero | tr '\0' 'x'; printf '\n'; } > "$W/harap"
jalan; kode batas-pas 0; isi batas-pas m.txt "$W/harap"
bersih
head -c 4100000 /dev/zero | tr '\0' 'x' > "$W/masuk"
jalan; kode terlalu-besar 1; pesan terlalu-besar "terlalu besar"

bersih
for i in $(seq 1 64); do printf 'vie::b%d.txt\nbuka(\n%d\n)tutup\n' "$i" "$i"; done > "$W/masuk"
jalan; kode enam-puluh-empat 0
n=$(ls "$P" | wc -l); if [ "$n" = 64 ]; then lulus; else beda "enam-puluh-empat: jumlah berkas $n"; fi
printf '37\n' > "$W/harap"; isi enam-puluh-empat b37.txt "$W/harap"
bersih
for i in $(seq 1 65); do printf 'vie::b%d.txt\nbuka(\n%d\n)tutup\n' "$i" "$i"; done > "$W/masuk"
jalan; kode enam-puluh-lima 1; pesan enam-puluh-lima "terlalu banyak blok"
n=$(ls "$P" | wc -l); if [ "$n" = 0 ]; then lulus; else beda "enam-puluh-lima: ada $n berkas padahal harusnya tidak ada"; fi

bersih
printf 'penghalang\n' > "$P/x.txt.vie-tmp"; printf 'penghalang\n' > "$W/harap"
printf 'vie::y.txt\nbuka(\nY\n)tutup\nvie::x.txt\nbuka(\nX\n)tutup\n' > "$W/masuk"
jalan; kode sementara-terhalang 2; pesan sementara-terhalang "berkas sementara"
ada_tidak sementara-terhalang y.txt; ada_tidak sementara-terhalang x.txt
isi sementara-terhalang x.txt.vie-tmp "$W/harap"
ada_tidak sementara-terhalang y.txt.vie-tmp

bersih; mkdir "$P/ro"; chmod 500 "$P/ro"
printf 'vie::ro/x.txt\nbuka(\nx\n)tutup\n' > "$W/masuk"
jalan; kode folder-baca-saja 2; pesan folder-baca-saja "tidak bisa membuat"; ada_tidak folder-baca-saja ro/x.txt
chmod 700 "$P/ro"

echo "UJI TULIS: $ok OK, $gagal BEDA"
[ $gagal -eq 0 ]
