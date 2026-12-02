# Terbitkan repository ke GitHub

Repository lokal ini sudah memiliki branch `main` dan remote `origin`:

`https://github.com/vianarasyaaa/VieUnicorn.git`

Buat repository **Private** dengan GitHub CLI, lalu kirim commit:

```bash
pkg install -y gh
gh auth login
gh auth setup-git
gh repo create vianarasyaaa/VieUnicorn --private
git push -u origin main
```

Setelah repository terbit, instalasi di perangkat lain:

```bash
pkg install -y gh git coreutils
gh auth login
gh auth setup-git
git clone https://github.com/vianarasyaaa/VieUnicorn.git
cd VieUnicorn
bash install-termux.sh
```

Untuk repository publik, ubah `--private` menjadi `--public`. Namun, karena source dapat dilihat dan dikloning dari repository publik, gunakan **Private** bila akses source perlu dibatasi.
