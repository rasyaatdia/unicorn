package ir

import (
	"crypto/sha256"
	"encoding/hex"
	"encoding/json"
	"fmt"
	"os"

	"unicorn26/internal/frontend"
)

const Format = "UNICORN26-IR"
const Version = "0.1.0"

type Artifact struct {
	Format       string            `json:"format"`
	Version      string            `json:"version"`
	Name         string            `json:"name,omitempty"`
	Target       string            `json:"target"`
	SourceSHA256 string            `json:"source_sha256"`
	Imports      []string          `json:"imports,omitempty"`
	Program      *frontend.Program `json:"program"`
}

func New(program *frontend.Program, source []byte, target string, imports []string) *Artifact {
	h := sha256.Sum256(source)
	return &Artifact{Format: Format, Version: Version, Name: program.Name, Target: target, SourceSHA256: hex.EncodeToString(h[:]), Imports: imports, Program: program}
}
func Write(path string, a *Artifact) error {
	data, err := json.MarshalIndent(a, "", "  ")
	if err != nil {
		return err
	}
	data = append(data, '\n')
	tmp := path + ".tmp"
	if err := os.WriteFile(tmp, data, 0644); err != nil {
		return err
	}
	if err := os.Rename(tmp, path); err != nil {
		_ = os.Remove(tmp)
		return err
	}
	return nil
}
func Read(path string) (*Artifact, error) {
	data, err := os.ReadFile(path)
	if err != nil {
		return nil, err
	}
	var a Artifact
	if err := json.Unmarshal(data, &a); err != nil {
		return nil, err
	}
	if a.Format != Format {
		return nil, fmt.Errorf("format berkas bukan %s", Format)
	}
	if a.Program == nil {
		return nil, fmt.Errorf("program IR kosong")
	}
	return &a, nil
}
