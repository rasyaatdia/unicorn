package main

import (
	"encoding/json"
	"fmt"
	"os"
	"path/filepath"
	"runtime"
	"sort"
	"strings"

	"unicorn26/internal/frontend"
	"unicorn26/internal/ir"
	"unicorn26/internal/loader"
	"unicorn26/internal/native"
	urun "unicorn26/internal/runtime"
	"unicorn26/internal/stdlib"
	"unicorn26/internal/targets"
)

var version = "26.0.0-bootstrap.27"

func main() { os.Exit(run(os.Args[1:])) }
func run(args []string) int {
	if len(args) == 0 {
		usage()
		return 2
	}
	switch args[0] {
	case "version", "--version", "-v":
		fmt.Printf("VieUnicorn 26 %s (%s/%s)\n", version, runtime.GOOS, runtime.GOARCH)
		return 0
	case "help", "--help", "-h":
		usage()
		return 0
	case "targets":
		fmt.Println("VieUnicorn 26 — matriks host VM/compiler bootstrap")
		fmt.Println("ID                 PLATFORM / PERANGKAT                         STATUS")
		for _, t := range targets.All() {
			fmt.Printf("%-18s %-48s %s\n", t.ID, t.Class, t.Status)
		}
		fmt.Println("portable-ir        artefak IR portabel; dijalankan oleh VM target")
		fmt.Println("\nCatatan: matriks ini menjelaskan target binary VM/compiler bootstrap.")
		fmt.Println(".uobj masih IR portabel; backend program native Linux x86-64/ARM64 tersedia untuk subset cetak teks literal.")
		fmt.Println("Status: cross-built = baru dibuat lintas; go-toolchain-listed = belum dibangun;")
		fmt.Println("requires-android-ndk = perlu NDK untuk external linking ABI tersebut.")
		return 0
	case "modules":
		mods := stdlib.Implemented()
		for _, m := range mods {
			fmt.Printf("parsial     %s\n", m)
		}
		fmt.Printf("\n%d modul memiliki implementasi runtime parsial.\n", len(mods))
		fmt.Println("Modul lain tercatat pada pustaka/manifest.json dan belum diporting; lihat docs/PUSTAKA.md.")
		return 0
	case "check":
		if len(args) < 2 {
			fmt.Fprintln(os.Stderr, "check membutuhkan berkas .un")
			return 2
		}
		_, _, _, err := compileSource(args[1], "portable-ir")
		if err != nil {
			fmt.Fprintln(os.Stderr, err)
			return 1
		}
		fmt.Printf("OK: %s\n", args[1])
		return 0
	case "build-native":
		out := ""
		target := "linux-x86_64"
		source := ""
		for i := 1; i < len(args); i++ {
			switch {
			case args[i] == "-o" && i+1 < len(args):
				i++
				out = args[i]
			case strings.HasPrefix(args[i], "-o="):
				out = strings.TrimPrefix(args[i], "-o=")
			case args[i] == "--target" && i+1 < len(args):
				i++
				target = args[i]
			case strings.HasPrefix(args[i], "--target="):
				target = strings.TrimPrefix(args[i], "--target=")
			case strings.HasPrefix(args[i], "-"):
				fmt.Fprintf(os.Stderr, "opsi build-native tidak dikenal: %s\n", args[i])
				return 2
			default:
				if source == "" {
					source = args[i]
				} else {
					fmt.Fprintf(os.Stderr, "argumen berlebih: %s\n", args[i])
					return 2
				}
			}
		}
		if source == "" {
			fmt.Fprintln(os.Stderr, "build-native membutuhkan berkas sumber .un")
			return 2
		}
		if out == "" {
			out = strings.TrimSuffix(source, filepath.Ext(source)) + "." + target + ".elf"
		}
		p, _, imports, err := compileSource(source, target)
		if err != nil {
			fmt.Fprintln(os.Stderr, err)
			return 1
		}
		if len(imports) != 0 {
			fmt.Fprintln(os.Stderr, "backend native tahap awal belum mendukung #masukan; hilangkan impor atau gunakan build IR")
			return 1
		}
		image, err := native.BuildELF(p, target)
		if err != nil {
			fmt.Fprintln(os.Stderr, err)
			return 1
		}
		f, err := os.OpenFile(out, os.O_WRONLY|os.O_CREATE|os.O_TRUNC, 0755)
		if err == nil {
			_, err = f.Write(image)
			closeErr := f.Close()
			if err == nil {
				err = closeErr
			}
		}
		if err != nil {
			fmt.Fprintln(os.Stderr, err)
			return 1
		}
		if err := os.Chmod(out, 0755); err != nil {
			fmt.Fprintln(os.Stderr, err)
			return 1
		}
		fmt.Printf("Native ELF dibangun: %s\nArsitektur: %s\nMode: executable mandiri, tanpa VM VieUnicorn\n", out, target)
		return 0
	case "build", "compile":
		// Terima flag sebelum maupun sesudah argumen sumber.
		out := ""
		target := "portable-ir"
		source := ""
		for i := 1; i < len(args); i++ {
			switch {
			case args[i] == "-o" && i+1 < len(args):
				i++
				out = args[i]
			case strings.HasPrefix(args[i], "-o="):
				out = strings.TrimPrefix(args[i], "-o=")
			case args[i] == "--target" && i+1 < len(args):
				i++
				target = args[i]
			case strings.HasPrefix(args[i], "--target="):
				target = strings.TrimPrefix(args[i], "--target=")
			case strings.HasPrefix(args[i], "-"):
				fmt.Fprintf(os.Stderr, "opsi build tidak dikenal: %s\n", args[i])
				return 2
			default:
				if source == "" {
					source = args[i]
				} else {
					fmt.Fprintf(os.Stderr, "argumen berlebih: %s\n", args[i])
					return 2
				}
			}
		}
		if source == "" {
			fmt.Fprintln(os.Stderr, "build membutuhkan berkas sumber .un")
			return 2
		}
		if out == "" {
			out = strings.TrimSuffix(source, filepath.Ext(source)) + ".uobj"
		}
		p, src, imports, err := compileSource(source, target)
		if err != nil {
			fmt.Fprintln(os.Stderr, err)
			return 1
		}
		a := ir.New(p, src, target, imports)
		if err := ir.Write(out, a); err != nil {
			fmt.Fprintln(os.Stderr, err)
			return 1
		}
		fmt.Printf("Dibangun: %s\nFormat: %s %s\nTarget runtime: %s\n", out, ir.Format, ir.Version, target)
		return 0
	case "run":
		if len(args) < 2 {
			fmt.Fprintln(os.Stderr, "run membutuhkan .un atau .uobj")
			return 2
		}
		file := args[1]
		var p *frontend.Program
		if strings.EqualFold(filepath.Ext(file), ".uobj") {
			a, err := ir.Read(file)
			if err != nil {
				fmt.Fprintln(os.Stderr, err)
				return 1
			}
			p = a.Program
		} else {
			compiled, _, _, err := compileSource(file, "portable-ir")
			if err != nil {
				fmt.Fprintln(os.Stderr, err)
				return 1
			}
			p = compiled
		}
		r := urun.New()
		if err := r.Run(p); err != nil {
			fmt.Fprintln(os.Stderr, "Unicorn runtime:", err)
			return 1
		}
		return 0
	case "dump-ir":
		if len(args) < 2 {
			fmt.Fprintln(os.Stderr, "dump-ir membutuhkan .un atau .uobj")
			return 2
		}
		var p *frontend.Program
		if filepath.Ext(args[1]) == ".uobj" {
			a, e := ir.Read(args[1])
			if e != nil {
				fmt.Fprintln(os.Stderr, e)
				return 1
			}
			p = a.Program
		} else {
			var err error
			p, _, _, err = compileSource(args[1], "portable-ir")
			if err != nil {
				fmt.Fprintln(os.Stderr, err)
				return 1
			}
		}
		b, _ := json.MarshalIndent(p, "", "  ")
		fmt.Println(string(b))
		return 0
	default:
		fmt.Fprintf(os.Stderr, "perintah tidak dikenal: %s\n", args[0])
		usage()
		return 2
	}
}

func compileSource(path, target string) (*frontend.Program, []byte, []string, error) {
	if _, ok := targets.Resolve(target); !ok {
		return nil, nil, nil, fmt.Errorf("target tidak dikenal: %s; jalankan `unicorn26 targets` untuk melihat matriks", target)
	}
	data, err := os.ReadFile(path)
	if err != nil {
		return nil, nil, nil, err
	}
	loaded, err := loader.Load(path)
	if err != nil {
		return nil, nil, nil, err
	}
	p, err := frontend.Parse(loaded.Tokens)
	if err != nil {
		return nil, nil, nil, err
	}
	if err = frontend.Analyze(p); err != nil {
		return nil, nil, nil, err
	}
	imports := loaded.Imports
	sort.Strings(imports)
	return p, data, imports, nil
}

func usage() {
	fmt.Printf(`VieUnicorn 26 — compiler bootstrap Rasya

Penggunaan:
  unicorn26 version
  unicorn26 targets
  unicorn26 modules
  unicorn26 check <berkas.un>
  unicorn26 build <berkas.un> [-o hasil.uobj] [--target portable-ir|<target-id>]
  unicorn26 build-native <berkas.un> [--target linux-x86_64|linux-arm64] [-o program]
  unicorn26 run <berkas.un|hasil.uobj>
  unicorn26 dump-ir <berkas.un|hasil.uobj>

Target VM/compiler bootstrap:
  Jalankan unicorn26 targets untuk daftar Linux, Android, Windows,
  macOS, BSD, dan WebAssembly yang tersedia dalam matriks.

Format .uobj adalah IR portabel yang dijalankan VM.
Build native Linux x86-64/ARM64 saat ini terbatas pada cetak teks literal.
Fitur bahasa lainnya masih memakai VM; backend native penuh belum selesai.
`)
}
