// Package targets describes operating-system/CPU combinations for which the
// pure-Go VieUnicorn bootstrap VM can be built with the matching Go toolchain.
// A target here identifies the VM host, not a native code-generation backend.
package targets

import "sort"

type Target struct {
	ID      string `json:"id"`
	GOOS    string `json:"goos"`
	GOARCH  string `json:"goarch"`
	Class   string `json:"class"`
	Status  string `json:"status"`
	Runtime string `json:"runtime"`
}

var all = []Target{
	{ID: "linux-x86_64", GOOS: "linux", GOARCH: "amd64", Class: "desktop/server", Status: "built-and-ran-on-host", Runtime: "native bootstrap VM"},
	{ID: "linux-arm64", GOOS: "linux", GOARCH: "arm64", Class: "mobile/desktop/server/embedded Linux", Status: "cross-built", Runtime: "native bootstrap VM"},
	{ID: "linux-386", GOOS: "linux", GOARCH: "386", Class: "legacy desktop/server", Status: "cross-built", Runtime: "native bootstrap VM"},
	{ID: "linux-arm", GOOS: "linux", GOARCH: "arm", Class: "ARM 32-bit devices", Status: "cross-built", Runtime: "native bootstrap VM"},
	{ID: "linux-riscv64", GOOS: "linux", GOARCH: "riscv64", Class: "RISC-V 64-bit devices", Status: "cross-built", Runtime: "native bootstrap VM"},
	{ID: "linux-loong64", GOOS: "linux", GOARCH: "loong64", Class: "LoongArch 64-bit devices", Status: "cross-built", Runtime: "native bootstrap VM"},
	{ID: "linux-ppc64le", GOOS: "linux", GOARCH: "ppc64le", Class: "POWER little-endian servers", Status: "cross-built", Runtime: "native bootstrap VM"},
	{ID: "linux-s390x", GOOS: "linux", GOARCH: "s390x", Class: "IBM Z servers", Status: "cross-built", Runtime: "native bootstrap VM"},
	{ID: "linux-mips64le", GOOS: "linux", GOARCH: "mips64le", Class: "MIPS 64-bit devices", Status: "go-toolchain-listed", Runtime: "native bootstrap VM"},
	{ID: "android-arm64", GOOS: "android", GOARCH: "arm64", Class: "Android ARM64 phones/tablets/TV", Status: "cross-built", Runtime: "Android linker / Termux"},
	{ID: "android-arm", GOOS: "android", GOARCH: "arm", Class: "Android ARM 32-bit devices", Status: "requires-android-ndk", Runtime: "Android linker"},
	{ID: "android-amd64", GOOS: "android", GOARCH: "amd64", Class: "Android x86-64 emulators/devices", Status: "requires-android-ndk", Runtime: "Android linker"},
	{ID: "android-386", GOOS: "android", GOARCH: "386", Class: "Android x86 emulators/devices", Status: "requires-android-ndk", Runtime: "Android linker"},
	{ID: "windows-amd64", GOOS: "windows", GOARCH: "amd64", Class: "Windows x86-64 PC", Status: "cross-built", Runtime: "PE executable"},
	{ID: "windows-arm64", GOOS: "windows", GOARCH: "arm64", Class: "Windows ARM64 PC/tablet", Status: "cross-built", Runtime: "PE executable"},
	{ID: "windows-386", GOOS: "windows", GOARCH: "386", Class: "Windows 32-bit PC", Status: "go-toolchain-listed", Runtime: "PE executable"},
	{ID: "windows-arm", GOOS: "windows", GOARCH: "arm", Class: "Windows ARM 32-bit", Status: "go-toolchain-listed", Runtime: "PE executable"},
	{ID: "darwin-amd64", GOOS: "darwin", GOARCH: "amd64", Class: "macOS Intel", Status: "cross-built", Runtime: "Mach-O executable"},
	{ID: "darwin-arm64", GOOS: "darwin", GOARCH: "arm64", Class: "macOS Apple Silicon", Status: "cross-built", Runtime: "Mach-O executable"},
	{ID: "freebsd-amd64", GOOS: "freebsd", GOARCH: "amd64", Class: "FreeBSD x86-64", Status: "cross-built", Runtime: "ELF executable"},
	{ID: "freebsd-arm64", GOOS: "freebsd", GOARCH: "arm64", Class: "FreeBSD ARM64", Status: "go-toolchain-listed", Runtime: "ELF executable"},
	{ID: "openbsd-amd64", GOOS: "openbsd", GOARCH: "amd64", Class: "OpenBSD x86-64", Status: "go-toolchain-listed", Runtime: "ELF executable"},
	{ID: "openbsd-arm64", GOOS: "openbsd", GOARCH: "arm64", Class: "OpenBSD ARM64", Status: "go-toolchain-listed", Runtime: "ELF executable"},
	{ID: "netbsd-amd64", GOOS: "netbsd", GOARCH: "amd64", Class: "NetBSD x86-64", Status: "go-toolchain-listed", Runtime: "ELF executable"},
	{ID: "netbsd-arm64", GOOS: "netbsd", GOARCH: "arm64", Class: "NetBSD ARM64", Status: "go-toolchain-listed", Runtime: "ELF executable"},
	{ID: "wasip1-wasm", GOOS: "wasip1", GOARCH: "wasm", Class: "WASI runtimes", Status: "cross-built", Runtime: "WASM module"},
	{ID: "js-wasm", GOOS: "js", GOARCH: "wasm", Class: "JavaScript/WebAssembly hosts", Status: "cross-built", Runtime: "WASM module with Go wasm host"},
}

func All() []Target {
	out := append([]Target(nil), all...)
	sort.Slice(out, func(i, j int) bool { return out[i].ID < out[j].ID })
	return out
}

func Resolve(id string) (Target, bool) {
	if id == "portable-ir" {
		return Target{ID: id, Status: "portable", Runtime: "portable IR executed by a target-specific VM"}, true
	}
	// Keep the original spelling as a stable compatibility alias.
	if id == "linux-amd64" {
		id = "linux-x86_64"
	}
	for _, t := range all {
		if t.ID == id {
			return t, true
		}
	}
	return Target{}, false
}
