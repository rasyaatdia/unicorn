# Termux: pasang dan mulai

## Instalasi

```bash
pkg update -y
pkg install -y git coreutils
git clone https://github.com/vianarasyaaa/VieUnicorn.git
cd VieUnicorn
bash install-termux.sh
```

Tidak perlu unzip setelah `git clone`. Kalau memakai ZIP dari halaman GitHub, ekstrak dahulu lalu masuk ke folder `VieUnicorn`.

## Buat dan jalankan program

```bash
mkdir -p ~/kode-unicorn
cd ~/kode-unicorn
cat > halo.un <<'UN'
#masukan <standar.layar>
program "Halo":
    :standar:layar: cetak("Halo, dunia!");
:selesai
:akhir
UN
visya jalankan halo.un
```

## Perintah

```bash
visya bantuan
visya jalankan halo.un
```

Perintah proyek (`cek`, `bangun`, `uji`, `pasang`) dijalankan dari direktori proyek yang memiliki `unicorn.vie`.

## Hapus perintah dari PATH

```bash
cd ~/VieUnicorn
bash uninstall-termux.sh
```

Source dan hasil build tidak dihapus. Untuk memasang lagi, jalankan `bash install-termux.sh`.

## Batas dukungan

Paket compiler yang disertakan saat ini ditujukan untuk Termux Android ARM64 (`aarch64`). Dukungan platform lain belum dijanjikan.
