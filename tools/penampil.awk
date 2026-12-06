# penampil.awk — nampilin satu halaman kode (nomor baris + warna + bungkus baris)
# Dipake `unicorn lihat`. Baca kode dari stdin, mulai dari baris ke-`mulai`.
# Variabel dari unicorn.sh: W jatah mulai nw lapor  +  warna: GUT KOM STR KEY NUM R
# Setelah penuh, jumlah baris sumber yang ke-render ditulis ke file `lapor`.

BEGIN {
  for (o = 1; o < 256; o++) ORD[sprintf("%c", o)] = o
  kunci["fungsi"] = 1; kunci["misal"] = 1; kunci["cetak"] = 1; kunci["kembalikan"] = 1
  WARNA["k"] = KEY; WARNA["s"] = STR; WARNA["c"] = KOM; WARNA["m"] = NUM; WARNA["n"] = R
  pakai = 0; konsum = 0
}

function lanjutan(c) { return (c in ORD) && ORD[c] >= 128 && ORD[c] < 192 }

{
  line = $0; sub(/\r$/, "", line); gsub(/\t/, "    ", line)
  # pecah jadi sel (satu karakter tampil per sel, aman buat UTF-8)
  nc = 0; lb = length(line)
  for (j = 1; j <= lb; j++) {
    c = substr(line, j, 1)
    if (nc > 0 && lanjutan(c)) cell[nc] = cell[nc] c
    else { nc++; cell[nc] = c }
  }
  perlu = (nc == 0) ? 1 : int((nc + W - 1) / W)
  if (pakai > 0 && pakai + perlu > jatah) exit

  # warnai per sel
  mode = "n"
  for (j = 1; j <= nc; j++) col[j] = "n"
  j = 1
  while (j <= nc) {
    c = cell[j]
    if (c == "\"") {
      col[j] = "s"; j++
      while (j <= nc) {
        col[j] = "s"
        if (cell[j] == "\\" && j < nc) { j++; col[j] = "s" }
        else if (cell[j] == "\"") { j++; break }
        j++
      }
      continue
    }
    if (c == "/" && cell[j + 1] == "/") { for (; j <= nc; j++) col[j] = "c"; break }
    if (c ~ /[A-Za-z_]/) {
      e = j; kata = ""
      while (e <= nc && cell[e] ~ /[A-Za-z0-9_]/) { kata = kata cell[e]; e++ }
      if (kata in kunci) for (q = j; q < e; q++) col[q] = "k"
      j = e; continue
    }
    if (c ~ /[0-9]/) { col[j] = "m"; j++; continue }
    j++
  }

  # cetak
  no = mulai + NR - 1
  s = sprintf("  %s%*d │%s ", GUT, nw, no, R)
  baris_tampil = 1; terakhir = ""
  for (j = 1; j <= nc; j++) {
    if (j > 1 && (j - 1) % W == 0) {
      s = s R "\n" sprintf("  %s%*s │%s ", GUT, nw, "", R); terakhir = ""
    }
    if (col[j] != terakhir) { s = s WARNA[col[j]]; terakhir = col[j] }
    s = s cell[j]
  }
  print s R
  pakai += perlu; konsum++
}

END { print konsum > lapor }
