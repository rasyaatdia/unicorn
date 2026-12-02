#!/bin/bash
# bash tests/uji-modul.sh   (dari folder VieUnicorn, setelah build/vie-tulis ada)
# Sistem modul dan pustaka standar. Proyek contoh: tests/fixture/modul-salam/ (salinan proyek kerja yang
# terbukti jalan). Tiap uji berjalan di salinan sementara, repo tidak disentuh.
# Uji bertanda [rekaman] memakai hasil yang direkam dari jalannya sendiri, bukan dihitung terpisah.
R=$PWD
T=$R/build/vie-tulis
B=$R/bibit/viesya-mini.elf
F=$R/tests/fixture/modul-salam
W=$(mktemp -d)
[ -n "$W" ] || { echo "mktemp gagal"; exit 2; }
trap 'rm -rf "$W"' EXIT
ok=0; gagal=0
lulus() { ok=$((ok+1)); }
beda() { gagal=$((gagal+1)); echo "BEDA $*"; }
baru() { rm -rf "$W/p"; mkdir "$W/p"; if [ "$1" = salin ]; then cp -r "$F"/. "$W/p"/; fi; }
tulis() { ( cd "$W/p" && "$T" < "$1" > /dev/null 2> "$W/tulis.err" ) || { beda "vie-tulis gagal: $(head -c 120 "$W/tulis.err")"; return 1; }; }
bangun() { ( cd "$W/p" && "$B" < "$1" > "$W/hasil" 2> "$W/gal" ); [ "$(head -c 4 "$W/hasil" | tail -c 3)" = ELF ]; }
pesan_galat() { cat "$W/hasil" "$W/gal" 2> /dev/null | head -c 300 | tr '\n' '|'; }
jalan_cocok() {
  if bangun "$2"; then
    chmod +x "$W/hasil"; "$W/hasil" < /dev/null > "$W/keluar" 2> /dev/null
    if cmp -s "$W/keluar" "$3"; then lulus; else beda "$1: keluaran beda :: $(head -c 150 "$W/keluar" | tr '\n' '|')"; fi
  else
    beda "$1: gagal dikompilasi :: $(pesan_galat)"
  fi
}
ukuran() { if [ "$(wc -c < "$W/p/$2")" = "$3" ]; then lulus; else beda "$1: ukuran $2 = $(wc -c < "$W/p/$2"), harusnya $3"; fi; }

for f in unicorn.vie salam.unh salam.un utama.un; do
  if [ -f "$F/$f" ]; then lulus; else beda "fixture: $F/$f tidak ada"; fi
done
printf 'halo Vie\ndobel: 20\n' > "$W/harap20"
printf 'halo Vie\ndobel: 42\n' > "$W/harap42"

baru salin
jalan_cocok demo-modul utama.un "$W/harap20"
if bangun utama.un && cp "$W/hasil" "$W/h1" && bangun utama.un && cmp -s "$W/h1" "$W/hasil"; then lulus; else beda "kompilasi dua kali: gagal atau tidak identik :: $(pesan_galat)"; fi

cat > "$W/layout2" << 'AKHIR'
vie::utama2.un
buka(
#masukan <standar.layar>
#masukan "salam.unh"
#masukan "salam.unh"
#masukan "salam.un"
program "Salam":
    :standar:teks: pesan = salam("Vie");
    :standar:layar: cetak(pesan);
    :standar:layar: cetak("dobel: " + dobel(BATAS));
:selesai
:akhir
)tutup
AKHIR
baru salin; tulis "$W/layout2"
jalan_cocok header-dimuat-dua-kali utama2.un "$W/harap20"

cat > "$W/layout4" << 'AKHIR'
vie::salam.unh ganti
buka(
#arahan_sekali
#masukan <standar.teks>
tetap BATAS = 21;
:bakal :standar:teks: salam(:standar:teks: nama);
:bakal dobel(n);
)tutup
AKHIR
baru salin; tulis "$W/layout4"
jalan_cocok header-berubah utama.un "$W/harap42"

cat > "$W/layout3" << 'AKHIR'
vie::hilang.un
buka(
#masukan <standar.layar>
#masukan "tidak-ada.unh"
program "Hilang":
    :standar:layar: cetak("x");
:selesai
:akhir
)tutup
AKHIR
baru salin; tulis "$W/layout3"
if bangun hilang.un; then
  beda "berkas masukan yang tidak ada malah diterima (menghasilkan ELF)"
elif cat "$W/hasil" "$W/gal" 2> /dev/null | grep -q 'baris 2'; then
  lulus
else
  beda "berkas hilang ditolak tapi pesannya tidak menunjuk baris 2 yang benar :: $(pesan_galat)"
fi

baru; cp "$F"/salam.unh "$F"/salam.un "$F"/utama.un "$W/p"/
if bangun utama.un; then
  beda "[rekaman] #masukan berkas lokal diterima tanpa unicorn.vie"
elif cat "$W/hasil" "$W/gal" 2> /dev/null | grep -q 'unicorn.vie'; then
  lulus
else
  beda "[rekaman] ditolak tanpa unicorn.vie tapi pesannya tidak menyebutnya :: $(pesan_galat)"
fi

cat > "$W/layout5" << 'AKHIR'
vie::catat.un
buka(
#masukan <standar.linux>
#masukan <standar.memori>
program "Catatan":
    :cetak: "tulis catatan: ";
    :standar:teks: isi = baca_teks();
    buat ok = :standar:linux: tambah_file("catatan.txt", isi + "; ");
    :standar:teks: semua = :standar:linux: baca_file("catatan.txt");
    :cetak: "isi catatan: " + semua;
    :standar:memori: bebas(semua);
:selesai
:akhir
)tutup
AKHIR
baru; tulis "$W/layout5"
ukuran catat-sumber catat.un 366
if bangun catat.un; then lulus; else beda "[rekaman] pustaka standar tanpa unicorn.vie gagal dikompilasi :: $(pesan_galat)"; fi
chmod +x "$W/hasil"; cp "$W/hasil" "$W/p/catat"
printf 'halo\n' > "$W/in1"; printf 'dunia\n' > "$W/in2"
printf 'tulis catatan: \nisi catatan: halo; \n' > "$W/o1"
printf 'tulis catatan: \nisi catatan: halo; dunia; \n' > "$W/o2"
printf 'halo; dunia; ' > "$W/berkas"
( cd "$W/p" && ./catat < "$W/in1" > "$W/k1" 2> /dev/null; echo $? > "$W/c1" )
( cd "$W/p" && ./catat < "$W/in2" > "$W/k2" 2> /dev/null; echo $? > "$W/c2" )
if cmp -s "$W/k1" "$W/o1" && [ "$(cat "$W/c1")" = 0 ]; then lulus; else beda "[rekaman] catat jalan 1 :: $(head -c 120 "$W/k1" | tr '\n' '|')"; fi
if cmp -s "$W/k2" "$W/o2" && [ "$(cat "$W/c2")" = 0 ]; then lulus; else beda "[rekaman] catat jalan 2 (harus menambah, bukan menimpa) :: $(head -c 120 "$W/k2" | tr '\n' '|')"; fi
if cmp -s "$W/p/catatan.txt" "$W/berkas"; then lulus; else beda "[rekaman] isi catatan.txt tidak sama dengan 'halo; dunia; '"; fi

echo "UJI MODUL: $ok OK, $gagal BEDA"
[ $gagal -eq 0 ]
