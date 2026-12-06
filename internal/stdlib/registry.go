package stdlib

import (
	"fmt"
	"sort"
)

type Module struct {
	Name        string
	Status      string
	Description string
}

var implemented = map[string]string{
	"standar.layar":      "Keluaran terminal dan masukan dasar.",
	"standar.teks":       "Operasi teks UTF-8, pencarian, potong, dan konversi.",
	"standar.bilangan":   "Konversi dan operasi bilangan dasar.",
	"standar.mengambang": "Fungsi matematika desimal.",
	"standar.larik":      "Larik dinamis dan operasi indeks.",
	"standar.aritmetika": "GCD, LCM, faktorial, pangkat, dan sisa bagi.",
	"standar.bit":        "Operasi bit pada bilangan bulat.",
	"standar.geometri":   "Rumus geometri dasar.",
	"standar.statistika": "Statistik dasar pada larik angka.",
	"standar.formatteks": "Pemformatan teks sederhana.",
	"standar.aljabar":    "Operasi aljabar dasar.",
	"standar.pola":       "Pencocokan pola sederhana.",
	"standar.hash":       "Hash non-kriptografis untuk kebutuhan umum.",
	"standar.berkas":     "Baca, tulis, tambah, ukuran, dan hapus berkas.",
	"standar.direktori":  "Operasi direktori.",
	"standar.lingkungan": "Variabel lingkungan proses.",
	"standar.waktu":      "Waktu dan jeda.",
	"standar.argumen":    "Argumen program.",
	"standar.peta":       "Peta nilai berbasis kunci teks.",
	"standar.antrean":    "Antrean FIFO.",
	"standar.tumpukan":   "Tumpukan LIFO.",
	"standar.bahasa":     "Utilitas bahasa Indonesia.",
}

var known = map[string]Module{}

func RegisterCatalog(rows []Module) {
	for _, m := range rows {
		known[m.Name] = m
	}
}
func IsKnown(name string) bool {
	_, ok := known[name]
	return ok
}
func IsImplemented(name string) bool { _, ok := implemented[name]; return ok }
func Description(name string) string { return implemented[name] }
func ValidateImport(name string) error {
	if !IsKnown(name) {
		return fmt.Errorf("pustaka %q tidak terdaftar", name)
	}
	if !IsImplemented(name) {
		return fmt.Errorf("pustaka %q terdaftar, tetapi implementasinya belum dipindahkan ke runtime Unicorn26; pemuatan diblokir agar tidak menghasilkan fungsi palsu", name)
	}
	return nil
}
func Implemented() []string {
	out := make([]string, 0, len(implemented))
	for n := range implemented {
		out = append(out, n)
	}
	sort.Strings(out)
	return out
}
