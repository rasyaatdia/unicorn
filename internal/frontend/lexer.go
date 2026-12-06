package frontend

import (
	"fmt"
	"strconv"
	"strings"
	"unicode"
	"unicode/utf8"
)

type Lexer struct {
	source string
	file   string
	offset int
	line   int
	column int
	tokens []Token
}

func Lex(file, source string) ([]Token, error) {
	l := &Lexer{source: source, file: file, line: 1, column: 1}
	for l.offset < len(l.source) {
		startLine, startColumn := l.line, l.column
		r, size := utf8.DecodeRuneInString(l.source[l.offset:])
		if r == '\r' {
			l.advance(size)
			if l.offset < len(l.source) && l.source[l.offset] == '\n' {
				l.advance(1)
			}
			l.emitAt(TokNewline, "\n", startLine, startColumn)
			l.line++
			l.column = 1
			continue
		}
		if r == '\n' {
			l.advance(size)
			l.emitAt(TokNewline, "\n", startLine, startColumn)
			l.line++
			l.column = 1
			continue
		}
		if r == ' ' || r == '\t' || r == '\f' {
			l.advance(size)
			continue
		}
		if r == '#' {
			for l.offset < len(l.source) && l.source[l.offset] != '\n' && l.source[l.offset] != '\r' {
				l.advance(1)
			}
			continue
		}
		if unicode.IsLetter(r) || r == '_' {
			start := l.offset
			for l.offset < len(l.source) {
				r2, n := utf8.DecodeRuneInString(l.source[l.offset:])
				if !unicode.IsLetter(r2) && !unicode.IsDigit(r2) && r2 != '_' {
					break
				}
				l.advance(n)
			}
			l.emitAt(TokIdent, l.source[start:l.offset], startLine, startColumn)
			continue
		}
		if r == '0' && l.offset+1 < len(l.source) && (l.source[l.offset+1] == 'x' || l.source[l.offset+1] == 'X' || l.source[l.offset+1] == 'b' || l.source[l.offset+1] == 'B' || l.source[l.offset+1] == 'o' || l.source[l.offset+1] == 'O') {
			start := l.offset
			l.advance(2)
			for l.offset < len(l.source) {
				c := l.source[l.offset]
				if (c >= '0' && c <= '9') || (c >= 'a' && c <= 'f') || (c >= 'A' && c <= 'F') {
					l.advance(1)
				} else {
					break
				}
			}
			text := l.source[start:l.offset]
			if _, err := strconv.ParseInt(text, 0, 64); err != nil {
				return nil, fmt.Errorf("%s:%d: angka basis tidak sah %q", file, startLine, text)
			}
			l.emitAt(TokNumber, text, startLine, startColumn)
			continue
		}
		if unicode.IsDigit(r) {
			start := l.offset
			dot := false
			for l.offset < len(l.source) {
				r2, n := utf8.DecodeRuneInString(l.source[l.offset:])
				if unicode.IsDigit(r2) {
					l.advance(n)
					continue
				}
				if r2 == '.' && !dot && l.offset+n < len(l.source) && l.source[l.offset+n] >= '0' && l.source[l.offset+n] <= '9' {
					dot = true
					l.advance(n)
					continue
				}
				break
			}
			text := l.source[start:l.offset]
			if _, err := strconv.ParseFloat(text, 64); err != nil {
				return nil, fmt.Errorf("%s:%d: angka tidak sah %q", file, startLine, text)
			}
			l.emitAt(TokNumber, text, startLine, startColumn)
			continue
		}
		if r == '"' || r == '\'' {
			quote := byte(r)
			startLine, startCol := l.line, l.column
			l.advance(size)
			var b strings.Builder
			closed := false
			for l.offset < len(l.source) {
				c := l.source[l.offset]
				if c == quote {
					l.advance(1)
					closed = true
					break
				}
				if c == '\n' || c == '\r' {
					return nil, fmt.Errorf("%s:%d:%d: teks belum ditutup", file, startLine, startCol)
				}
				if c == '\\' {
					l.advance(1)
					if l.offset >= len(l.source) {
						break
					}
					e := l.source[l.offset]
					l.advance(1)
					switch e {
					case 'n':
						b.WriteByte('\n')
					case 'r':
						b.WriteByte('\r')
					case 't':
						b.WriteByte('\t')
					case '\\':
						b.WriteByte('\\')
					case '"':
						b.WriteByte('"')
					case '\'':
						b.WriteByte('\'')
					case '0':
						b.WriteByte(0)
					default:
						return nil, fmt.Errorf("%s:%d:%d: escape tidak dikenal \\%c", file, l.line, l.column, e)
					}
					continue
				}
				r2, n := utf8.DecodeRuneInString(l.source[l.offset:])
				b.WriteRune(r2)
				l.advance(n)
			}
			if !closed {
				return nil, fmt.Errorf("%s:%d:%d: teks belum ditutup", file, startLine, startCol)
			}
			l.tokens = append(l.tokens, Token{Kind: TokString, Text: b.String(), Line: startLine, Column: startCol, File: file})
			continue
		}
		kind := TokEOF
		switch r {
		case '(':
			kind = TokLParen
		case ')':
			kind = TokRParen
		case '[':
			kind = TokLBracket
		case ']':
			kind = TokRBracket
		case ',':
			kind = TokComma
		case '.':
			kind = TokDot
		case '=':
			kind = TokEqual
		case '+':
			kind = TokPlus
		case '-':
			kind = TokMinus
		case '*':
			kind = TokStar
		case '/':
			kind = TokSlash
		case '%':
			kind = TokPercent
		case '!':
			kind = TokBang
		case '<':
			kind = TokLess
		case '>':
			kind = TokGreater
		default:
			return nil, fmt.Errorf("%s:%d:%d: karakter tidak dikenal %q", file, l.line, l.column, r)
		}
		l.advance(size)
		l.emitAt(kind, string(r), startLine, startColumn)
	}
	l.tokens = append(l.tokens, Token{Kind: TokEOF, Text: "<akhir>", Line: l.line, Column: l.column, File: file})
	return l.tokens, nil
}

func (l *Lexer) advance(n int) { l.offset += n; l.column += n }
func (l *Lexer) emitAt(k TokenKind, text string, line, column int) {
	l.tokens = append(l.tokens, Token{Kind: k, Text: text, Line: line, Column: column, File: l.file})
}
