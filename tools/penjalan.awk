# penjalan.awk — penjalan mini buat `unicorn jalankan file.un`
# Ngerti: fungsi utama() { ... }, misal x = ..., x = ..., cetak(...)
# Ekspresi: teks "..", angka, variabel, + - * / %, kurung, komentar //
# Keluaran program ke stdout; eror/ringkasan ke stderr (dibaca unicorn.sh).

function tipe(v) { return substr(v, 1, 1) }
function isi(v)  { return substr(v, 2) }
function fmt(x)  { return sprintf("%.15g", x + 0) }

function galat(baris, judul, kenapa, saran) {
  printf "GALAT\001%d\001%s\001%s\001%s\n", baris, judul, kenapa, saran > "/dev/stderr"
  exit 3
}

function pangkas(s) { gsub(/^[ \t]+|[ \t]+$/, "", s); return s }

# buang komentar // yang ada di luar tanda kutip
function tanpa_komentar(s,    i, c, d, dalam, hasil) {
  dalam = 0; hasil = ""
  for (i = 1; i <= length(s); i++) {
    c = substr(s, i, 1); d = substr(s, i + 1, 1)
    if (dalam) {
      hasil = hasil c
      if (c == "\\") { hasil = hasil d; i++ }
      else if (c == "\"") dalam = 0
      continue
    }
    if (c == "\"") { dalam = 1; hasil = hasil c; continue }
    if (c == "/" && d == "/") break
    hasil = hasil c
  }
  return hasil
}

function token(s, baris,    i, ls, c, j, k, buf, ok, num) {
  nt = 0; i = 1; ls = length(s)
  while (i <= ls) {
    c = substr(s, i, 1)
    if (c == " " || c == "\t") { i++; continue }
    if (c == "\"") {
      buf = ""; ok = 0; i++
      while (i <= ls) {
        c = substr(s, i, 1)
        if (c == "\\") {
          k = substr(s, i + 1, 1)
          if (k == "n") buf = buf "\n"
          else if (k == "t") buf = buf "\t"
          else if (k == "\"") buf = buf "\""
          else if (k == "\\") buf = buf "\\"
          else galat(baris, "escape \\" k " gak dikenal", "di dalem teks cuma ada \\n, \\t, \\\" sama \\\\", "ganti jadi salah satu dari itu, atau hapus garis miringnya")
          i += 2; continue
        }
        if (c == "\"") { ok = 1; i++; break }
        buf = buf c; i++
      }
      if (!ok) galat(baris, "tanda kutip belum ditutup", "teks harus diapit dua tanda kutip", "tambahin \" di ujung teksnya")
      nt++; TT[nt] = "s"; TV[nt] = buf; continue
    }
    if (c ~ /[0-9]/) {
      j = i
      while (j <= ls && substr(s, j, 1) ~ /[0-9.]/) j++
      num = substr(s, i, j - i)
      if (num ~ /\..*\./) galat(baris, "angka \"" num "\" ngaco", "angka cuma boleh punya satu titik desimal", "benerin jadi kayak 3.14")
      nt++; TT[nt] = "n"; TV[nt] = num; i = j; continue
    }
    if (c ~ /[A-Za-z_]/) {
      j = i
      while (j <= ls && substr(s, j, 1) ~ /[A-Za-z0-9_]/) j++
      nt++; TT[nt] = "i"; TV[nt] = substr(s, i, j - i); i = j; continue
    }
    if (index("+-*/%(),", c) > 0) { nt++; TT[nt] = "o"; TV[nt] = c; i++; continue }
    galat(baris, "karakter \"" c "\" gak dikenal", "di ekspresi cuma boleh teks, angka, variabel, + - * / % sama kurung", "hapus karakternya, atau taro di dalem tanda kutip kalo emang bagian teks")
  }
}

function hitung(op, a, b, baris,    x, y) {
  if (op == "+") {
    if (tipe(a) == "S" || tipe(b) == "S") return "S" isi(a) isi(b)
    return "N" fmt(isi(a) + isi(b))
  }
  if (tipe(a) == "S" || tipe(b) == "S")
    galat(baris, "teks gak bisa dioperasiin pake \"" op "\"", "cuma + yang bisa dipake buat nyambungin teks; - * / % khusus angka", "pake + buat nyambung teks, atau ganti jadi angka")
  x = isi(a) + 0; y = isi(b) + 0
  if (op == "-") return "N" fmt(x - y)
  if (op == "*") return "N" fmt(x * y)
  if (y == 0) galat(baris, "dibagi nol bjir", "bagi sama nol bikin hasilnya gak terdefinisi, program langsung mogok", "cek pembagi-nya gak nol sebelum dipake")
  if (op == "/") return "N" fmt(x / y)
  return "N" fmt(x - y * int(x / y))
}

function dasar(baris,    v, nm) {
  if (P > nt) galat(baris, "ekspresinya kepotong", "abis operator atau kurung harus ada nilai lagi", "lengkapin ekspresinya")
  if (TT[P] == "s") { v = "S" TV[P]; P++; return v }
  if (TT[P] == "n") { v = "N" fmt(TV[P]); P++; return v }
  if (TT[P] == "i") {
    nm = TV[P]; P++
    if (!(nm in V)) galat(baris, "variabel \"" nm "\" belum dibikin", "variabel harus dibikin dulu pake misal sebelum dipake", "tambahin baris misal " nm " = ... di atas baris ini")
    return V[nm]
  }
  if (TT[P] == "o" && TV[P] == "(") {
    P++
    v = ekspr(baris)
    if (P > nt || TT[P] != "o" || TV[P] != ")") galat(baris, "kurung buka gak ada pasangannya", "tiap ( harus punya ) buat nutup", "tambahin ) di ujung ekspresi")
    P++
    return v
  }
  galat(baris, "\"" TV[P] "\" nyasar di ekspresi", "di posisi ini harusnya ada nilai (teks, angka, atau variabel)", "hapus atau pindahin tandanya")
}

function satu(baris,    v) {
  if (P <= nt && TT[P] == "o" && TV[P] == "-") {
    P++; v = satu(baris)
    if (tipe(v) != "N") galat(baris, "teks gak bisa dinegatifin", "tanda - di depan cuma buat angka", "hapus tanda - nya")
    return "N" fmt(-isi(v))
  }
  return dasar(baris)
}

function suku(baris,    v, w, op) {
  v = satu(baris)
  while (P <= nt && TT[P] == "o" && (TV[P] == "*" || TV[P] == "/" || TV[P] == "%")) {
    op = TV[P]; P++; w = satu(baris); v = hitung(op, v, w, baris)
  }
  return v
}

function ekspr(baris,    v, w, op) {
  v = suku(baris)
  while (P <= nt && TT[P] == "o" && (TV[P] == "+" || TV[P] == "-")) {
    op = TV[P]; P++; w = suku(baris); v = hitung(op, v, w, baris)
  }
  return v
}

# ekspresi penuh dari teks, harus abis tanpa sisa
function nilai(s, baris,    v) {
  token(s, baris); P = 1
  if (nt == 0) galat(baris, "nilainya kosong", "abis tanda = harus ada nilai", "isi nilainya, contoh: misal nama = \"Unicorn\"")
  v = ekspr(baris)
  if (P <= nt) galat(baris, "ada sisa yang gak kebaca: \"" TV[P] "\"", "ekspresi udah selesai tapi masih ada token nyisa", "cek typo, atau pisahin jadi baris sendiri")
  return v
}

function eksekusi(t, baris,    nm, rhs, inner, o, kata) {
  if (t ~ /^cetak[ \t]*\(/) {
    if (t !~ /\)$/) galat(baris, "cetak(...) kurungnya gak ditutup", "cetak harus diakhiri tanda )", "tambahin ) di ujung baris")
    inner = t; sub(/^cetak[ \t]*\(/, "", inner); sub(/\)$/, "", inner)
    token(inner, baris); P = 1; o = ""
    if (nt > 0) {
      o = isi(ekspr(baris))
      while (P <= nt && TT[P] == "o" && TV[P] == ",") { P++; o = o " " isi(ekspr(baris)) }
      if (P <= nt) galat(baris, "ada sisa yang gak kebaca: \"" TV[P] "\"", "isi cetak(...) udah selesai tapi masih ada token nyisa", "pisahin nilai pake koma, atau cek kurungnya")
    }
    OUT[++nO] = o
    return
  }
  if (t ~ /^misal([ \t]|$)/) {
    if (t !~ /^misal[ \t]+[A-Za-z_][A-Za-z0-9_]*[ \t]*=/)
      galat(baris, "nulis misal-nya ngaco", "bikin variabel itu bentuknya misal nama = nilai", "tulis kayak gini: misal nama = \"Unicorn\"")
    nm = t; sub(/^misal[ \t]+/, "", nm); sub(/[ \t]*=.*$/, "", nm)
    if (nm == "misal" || nm == "cetak" || nm == "fungsi" || nm == "kembalikan")
      galat(baris, "nama \"" nm "\" kata kunci, gak boleh dipake", "kata kunci bahasa gak bisa jadi nama variabel", "ganti namanya")
    rhs = t; sub(/^[^=]*=/, "", rhs)
    V[nm] = nilai(rhs, baris)
    return
  }
  if (t ~ /^[A-Za-z_][A-Za-z0-9_]*[ \t]*=([^=]|$)/) {
    nm = t; sub(/[ \t]*=.*$/, "", nm)
    if (!(nm in V)) galat(baris, "variabel \"" nm "\" belum dibikin", "buat ngubah nilai, variabelnya harus udah ada", "bikin dulu: misal " nm " = ...")
    rhs = t; sub(/^[^=]*=/, "", rhs)
    V[nm] = nilai(rhs, baris)
    return
  }
  kata = t; sub(/[^A-Za-z0-9_].*$/, "", kata)
  galat(baris, "perintah \"" (kata == "" ? t : kata) "\" gak dikenal", "mode jalankan baru ngerti misal, ngubah variabel, sama cetak(...)", "cek typo, atau jadiin komentar pake //")
}

{ sub(/\r$/, ""); L[NR] = $0; n = NR }

END {
  depth = 0; ada_utama = 0; nS = 0; dalam_utama = 0; lewat = 0
  for (i = 1; i <= n; i++) {
    t = pangkas(tanpa_komentar(L[i]))
    if (t == "") continue
    if (depth == 0) {
      if (t == "}") galat(i, "kurung kurawal tutup kelebihan", "ada } yang gak punya pasangan {", "hapus } yang kelebihan")
      if (t !~ /^fungsi([ \t]|$)/)
        galat(i, "kode nyasar di luar fungsi", "di mode jalankan semua kode harus ada di dalem fungsi", "taruh di dalem: fungsi utama() { ... }")
      if (t !~ /^fungsi[ \t]+[A-Za-z_][A-Za-z0-9_]*[ \t]*\([ \t]*\)[ \t]*\{$/)
        galat(i, "nulis fungsi-nya ngaco", "bentuknya harus fungsi nama() { dengan { di baris yang sama", "tulis kayak gini: fungsi utama() {")
      nm = t; sub(/^fungsi[ \t]+/, "", nm); sub(/[ \t]*\(.*$/, "", nm)
      if (nm == "utama") {
        if (ada_utama) galat(i, "fungsi utama ditulis dua kali", "program cuma boleh punya satu titik masuk", "gabungin jadi satu fungsi utama")
        ada_utama = 1; dalam_utama = 1
      } else { lewat++; dalam_utama = 0 }
      depth = 1; akhir_buka = i
      continue
    }
    if (t == "}") { depth = 0; dalam_utama = 0; continue }
    if (t ~ /\{$/) galat(i, "blok di dalem fungsi belum didukung", "mode jalankan masih lurus-lurus aja: misal, ngubah variabel, cetak", "hapus bloknya, atau pake mode bangun buat kode yang lebih rumit")
    if (dalam_utama) { S[++nS] = t; SB[nS] = i }
  }
  if (depth > 0) galat(akhir_buka, "blok fungsi belum ditutup", "ada { yang belum punya pasangan }", "tambahin } di akhir fungsi")
  if (!ada_utama) galat(1, "fungsi utama gak ada", "mode jalankan butuh titik masuk bernama utama", "tambahin: fungsi utama() { ... }")

  nO = 0
  for (k = 1; k <= nS; k++) eksekusi(S[k], SB[k])
  for (j = 1; j <= nO; j++) print OUT[j]
  printf "SAH\001%d\001%d\001%d\n", nO, lewat, nS > "/dev/stderr"
}
