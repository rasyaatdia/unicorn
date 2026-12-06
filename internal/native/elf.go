// Package native emits tiny, freestanding Linux ELF executables for the first
// native-code milestone. It intentionally supports a small, explicit subset.
package native

import (
	"encoding/binary"
	"fmt"
	"math"

	"unicorn26/internal/frontend"
)

const (
	elfHeaderSize     = 64
	programHeaderSize = 56
	imageBase         = uint64(0x400000)
	codeOffset        = elfHeaderSize + programHeaderSize
)

// BuildELF compiles the initial native subset for Linux x86-64 or ARM64.
// Supported programs contain only `cetak "teks literal"` statements.
func BuildELF(program *frontend.Program, target string) ([]byte, error) {
	lines, err := collectPrintLiterals(program)
	if err != nil {
		return nil, err
	}

	var code, data []byte
	var machine uint16
	switch target {
	case "linux-x86_64", "linux-amd64":
		machine = 62 // EM_X86_64
		code, data, err = buildX8664(lines)
	case "linux-arm64":
		machine = 183 // EM_AARCH64
		code, data, err = buildARM64(lines)
	default:
		return nil, fmt.Errorf("backend native ELF tahap awal hanya mendukung linux-x86_64 dan linux-arm64, bukan %q", target)
	}
	if err != nil {
		return nil, err
	}
	payload := append(code, data...)
	return makeELF64(machine, payload), nil
}

func collectPrintLiterals(program *frontend.Program) ([][]byte, error) {
	lines := make([][]byte, 0, len(program.Body))
	for _, stmt := range program.Body {
		if stmt == nil {
			continue
		}
		if stmt.Kind != "print" || stmt.Expr == nil || stmt.Expr.Kind != "string" {
			return nil, fmt.Errorf("baris %d: backend native tahap awal hanya mendukung `cetak` dengan teks literal; pernyataan %q belum didukung", stmt.Line, stmt.Kind)
		}
		text := append([]byte(stmt.Expr.Text), '\n')
		if uint64(len(text)) > math.MaxUint32 {
			return nil, fmt.Errorf("baris %d: teks cetak terlalu panjang untuk backend native", stmt.Line)
		}
		lines = append(lines, text)
	}
	return lines, nil
}

func makeELF64(machine uint16, payload []byte) []byte {
	fileSize := uint64(codeOffset + len(payload))
	out := make([]byte, int(fileSize))

	// ELF identification.
	copy(out[0:4], []byte{0x7f, 'E', 'L', 'F'})
	out[4] = 2 // ELFCLASS64
	out[5] = 1 // ELFDATA2LSB
	out[6] = 1 // EV_CURRENT
	out[7] = 0 // ELFOSABI_SYSV

	// ELF64 header.
	binary.LittleEndian.PutUint16(out[16:18], 2) // ET_EXEC
	binary.LittleEndian.PutUint16(out[18:20], machine)
	binary.LittleEndian.PutUint32(out[20:24], 1) // EV_CURRENT
	binary.LittleEndian.PutUint64(out[24:32], imageBase+codeOffset)
	binary.LittleEndian.PutUint64(out[32:40], elfHeaderSize)
	binary.LittleEndian.PutUint16(out[52:54], elfHeaderSize)
	binary.LittleEndian.PutUint16(out[54:56], programHeaderSize)
	binary.LittleEndian.PutUint16(out[56:58], 1) // one PT_LOAD
	binary.LittleEndian.PutUint16(out[58:60], 64)

	// Single read+execute load segment, with no external interpreter.
	ph := out[elfHeaderSize : elfHeaderSize+programHeaderSize]
	binary.LittleEndian.PutUint32(ph[0:4], 1) // PT_LOAD
	binary.LittleEndian.PutUint32(ph[4:8], 5) // PF_R | PF_X
	binary.LittleEndian.PutUint64(ph[8:16], 0)
	binary.LittleEndian.PutUint64(ph[16:24], imageBase)
	binary.LittleEndian.PutUint64(ph[24:32], imageBase)
	binary.LittleEndian.PutUint64(ph[32:40], fileSize)
	binary.LittleEndian.PutUint64(ph[40:48], fileSize)
	binary.LittleEndian.PutUint64(ph[48:56], 0x1000)

	copy(out[codeOffset:], payload)
	return out
}

func buildX8664(lines [][]byte) ([]byte, []byte, error) {
	const printCodeSize = 24
	const exitCodeSize = 9
	codeSize := len(lines)*printCodeSize + exitCodeSize
	code := make([]byte, 0, codeSize)
	var data []byte

	for i, line := range lines {
		if uint64(len(line)) > math.MaxUint32 {
			return nil, nil, fmt.Errorf("teks terlalu panjang")
		}
		// write(1, data, len): mov eax,1; mov edi,1; lea rsi,[rip+disp32];
		// mov edx,len; syscall.
		code = append(code, 0xB8, 0x01, 0, 0, 0)
		code = append(code, 0xBF, 0x01, 0, 0, 0)
		leaStart := i*printCodeSize + 10
		leaEnd := leaStart + 7
		dataOffset := codeSize + len(data)
		disp := int32(dataOffset - leaEnd)
		code = append(code, 0x48, 0x8D, 0x35)
		var d [4]byte
		binary.LittleEndian.PutUint32(d[:], uint32(disp))
		code = append(code, d[:]...)
		code = append(code, 0xBA)
		binary.LittleEndian.PutUint32(d[:], uint32(len(line)))
		code = append(code, d[:]...)
		code = append(code, 0x0F, 0x05)
		data = append(data, line...)
	}
	// exit(0): mov eax,60; xor edi,edi; syscall.
	code = append(code, 0xB8, 0x3C, 0, 0, 0, 0x31, 0xFF, 0x0F, 0x05)
	return code, data, nil
}

func buildARM64(lines [][]byte) ([]byte, []byte, error) {
	const printInstructionCount = 5
	const exitInstructionCount = 3
	codeSize := (len(lines)*printInstructionCount + exitInstructionCount) * 4
	code := make([]byte, 0, codeSize)
	var data []byte

	appendInstruction := func(word uint32) {
		var buf [4]byte
		binary.LittleEndian.PutUint32(buf[:], word)
		code = append(code, buf[:]...)
	}
	movz := func(register uint32, value uint16) uint32 {
		return 0xD2800000 | (uint32(value) << 5) | register
	}
	for i, line := range lines {
		if len(line) > math.MaxUint16 {
			return nil, nil, fmt.Errorf("teks baris %d melebihi batas 65535 byte untuk backend ARM64 tahap awal", i+1)
		}
		// write(1, data, len): x0=1, x1=ADR(data), x2=len, x8=64, svc #0.
		appendInstruction(movz(0, 1))
		adrPC := i*printInstructionCount*4 + 4
		dataOffset := codeSize + len(data)
		adr := dataOffset - adrPC
		if adr < -(1<<20) || adr >= (1<<20) {
			return nil, nil, fmt.Errorf("program terlalu besar untuk jangkauan ADR ARM64 tahap awal")
		}
		appendInstruction(encodeADR(1, int64(adr)))
		appendInstruction(movz(2, uint16(len(line))))
		appendInstruction(movz(8, 64))
		appendInstruction(0xD4000001) // svc #0
		data = append(data, line...)
	}
	// exit(0): x0=0, x8=93, svc #0.
	appendInstruction(movz(0, 0))
	appendInstruction(movz(8, 93))
	appendInstruction(0xD4000001)
	return code, data, nil
}

func encodeADR(register uint32, offset int64) uint32 {
	imm := uint64(offset) & 0x1FFFFF
	immlo := uint32(imm & 0x3)
	immhi := uint32((imm >> 2) & 0x7FFFF)
	return 0x10000000 | (immlo << 29) | (immhi << 5) | (register & 0x1F)
}
