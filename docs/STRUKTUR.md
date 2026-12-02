# Struktur repository

```text
VieUnicorn/
├── README.md
├── LICENSE
├── NOTICE.md
├── install-termux.sh
├── uninstall-termux.sh
├── bibit/
│   ├── viesya-mini.elf       # compiler bootstrap ARM64
│   ├── sumber.un             # source compiler self-hosted
│   ├── pustaka/              # pustaka standar dan platform
│   └── emas/                 # keluaran acuan tes
├── alat/                     # source alat pengelola proyek
├── contoh/                   # contoh belajar
├── contoh-proyek/            # proyek contoh untuk visya
├── tests/
│   ├── kasus/                # program uji regresi
│   ├── fixture/              # data uji
│   └── uji-*.sh              # skrip pengujian
└── docs/                     # panduan ringkas
```

`build/` dibuat otomatis saat compiler atau alat proyek dijalankan. Folder ini tidak disimpan di Git.
