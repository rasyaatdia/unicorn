package loader

import (
	"bufio"
	"fmt"
	"os"
	"path/filepath"
	"regexp"
	"strings"

	"unicorn26/internal/frontend"
	"unicorn26/internal/stdlib"
)

var angleImport = regexp.MustCompile(`^\s*#masukan\s*<([^>]+)>\s*$`)
var fileImport = regexp.MustCompile(`^\s*#masukan\s*["']([^"']+)["']\s*$`)

type Loaded struct {
	Tokens  []frontend.Token
	Imports []string
	Files   []string
}
type Loader struct {
	visited map[string]bool
	imports map[string]bool
	tokens  []frontend.Token
	files   []string
}

func Load(path string) (*Loaded, error) {
	abs, err := filepath.Abs(path)
	if err != nil {
		return nil, err
	}
	l := &Loader{visited: map[string]bool{}, imports: map[string]bool{}}
	if err := l.loadFile(abs); err != nil {
		return nil, err
	}
	l.tokens = append(l.tokens, frontend.Token{Kind: frontend.TokEOF, Text: "<akhir>"})
	var imports []string
	for n := range l.imports {
		imports = append(imports, n)
	}
	return &Loaded{Tokens: l.tokens, Imports: imports, Files: l.files}, nil
}

func (l *Loader) loadFile(path string) error {
	abs, err := filepath.Abs(path)
	if err != nil {
		return err
	}
	abs = filepath.Clean(abs)
	if l.visited[abs] {
		return nil
	}
	l.visited[abs] = true
	f, err := os.Open(abs)
	if err != nil {
		return fmt.Errorf("tidak dapat membuka %s: %w", abs, err)
	}
	defer f.Close()
	l.files = append(l.files, abs)
	s := bufio.NewScanner(f)
	s.Buffer(make([]byte, 4096), 4*1024*1024)
	var src strings.Builder
	for s.Scan() {
		line := s.Text()
		if m := angleImport.FindStringSubmatch(line); m != nil {
			name := strings.TrimSpace(m[1])
			if err := stdlib.ValidateImport(name); err != nil {
				return fmt.Errorf("%s: %w", abs, err)
			}
			l.imports[name] = true
			continue
		}
		if m := fileImport.FindStringSubmatch(line); m != nil {
			child := m[1]
			if !filepath.IsAbs(child) {
				child = filepath.Join(filepath.Dir(abs), child)
			}
			if err := l.loadFile(child); err != nil {
				return err
			}
			continue
		}
		// Arahan sekali dan komentar biasa diproses lexer sebagai komentar.
		src.WriteString(line)
		src.WriteByte('\n')
	}
	if err := s.Err(); err != nil {
		return err
	}
	tokens, err := frontend.Lex(abs, src.String())
	if err != nil {
		return err
	}
	if len(tokens) > 0 && tokens[len(tokens)-1].Kind == frontend.TokEOF {
		tokens = tokens[:len(tokens)-1]
	}
	l.tokens = append(l.tokens, tokens...)
	return nil
}
