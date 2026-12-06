package frontend

import (
	"fmt"
	"strconv"
	"strings"
)

type Parser struct {
	tokens      []Token
	pos         int
	programName string
}

func Parse(tokens []Token) (*Program, error) {
	p := &Parser{tokens: tokens}
	body, err := p.parseBlock(map[string]bool{"<akhir>": true})
	if err != nil {
		return nil, err
	}
	p.skipLines()
	if p.peek().Kind != TokEOF {
		return nil, diag(p.peek(), "teks tambahan setelah akhir program")
	}
	return &Program{Name: p.programName, Body: body}, nil
}

func (p *Parser) parseBlock(stops map[string]bool) ([]*Stmt, error) {
	var out []*Stmt
	for {
		p.skipLines()
		t := p.peek()
		if t.Kind == TokEOF || stops[t.Text] {
			return out, nil
		}
		if t.Text == "akhir" {
			p.next()
			continue
		}
		s, err := p.parseStmt()
		if err != nil {
			return nil, err
		}
		if s != nil {
			out = append(out, s)
		}
		// Parser ekspresi berhenti pada newline; beberapa parser blok mengonsumsi
		// newline penutupnya sendiri, jadi blok cukup melompati baris kosong.
		p.skipLines()
	}
}

func (p *Parser) parseStmt() (*Stmt, error) {
	t := p.peek()
	if t.Kind == TokEOF {
		return nil, nil
	}
	if t.Text == "program" {
		p.next()
		if p.peek().Kind == TokString {
			p.programName = p.next().Text
		}
		return nil, nil
	}
	if t.Text == "selesai" {
		p.next()
		return nil, nil
	}
	switch t.Text {
	case "buat", "ubah", "tetap":
		p.next()
		if t.Text == "ubah" {
			target, err := p.parseExpr(1)
			if err != nil {
				return nil, err
			}
			if _, err := p.expect(TokEqual, "'='"); err != nil {
				return nil, err
			}
			value, err := p.parseExpr(1)
			if err != nil {
				return nil, err
			}
			if target.Kind == "name" {
				return &Stmt{Kind: "assign", Name: target.Name, Expr: value, Line: t.Line}, nil
			}
			return &Stmt{Kind: "set", Expr: target, Expr2: value, Line: t.Line}, nil
		}
		name := p.expectIdent("nama variabel")
		if name.Text == "" {
			return nil, diag(p.peek(), "nama variabel diperlukan")
		}
		if _, err := p.expect(TokEqual, "'='"); err != nil {
			return nil, err
		}
		e, err := p.parseExpr(1)
		if err != nil {
			return nil, err
		}
		kind := map[string]string{"buat": "define", "tetap": "const"}[t.Text]
		return &Stmt{Kind: kind, Name: name.Text, Expr: e, Line: t.Line}, nil
	case "teks", "desimal":
		p.next()
		name := p.expectIdent("nama variabel setelah tipe")
		if name.Text == "" {
			return nil, diag(p.peek(), "nama variabel diperlukan")
		}
		if _, err := p.expect(TokEqual, "'='"); err != nil {
			return nil, err
		}
		e, err := p.parseExpr(1)
		if err != nil {
			return nil, err
		}
		return &Stmt{Kind: "typed_define", Name: name.Text, Type: t.Text, Expr: e, Line: t.Line}, nil
	case "cetak":
		// cetak(...) adalah pemanggilan fungsi; cetak ... adalah pernyataan keluaran.
		if p.peekN(1).Kind == TokLParen {
			e, err := p.parseExpr(1)
			return &Stmt{Kind: "expression", Expr: e, Line: t.Line}, err
		}
		p.next()
		e, err := p.parseExpr(1)
		if err != nil {
			return nil, err
		}
		return &Stmt{Kind: "print", Expr: e, Line: t.Line}, nil
	case "jika":
		return p.parseIf()
	case "selama":
		return p.parseWhile()
	case "ulang":
		return p.parseRangeLoop()
	case "fungsi":
		return p.parseFunction(false)
	case "bakal":
		return p.parseFunction(true)
	case "kembalikan":
		p.next()
		var e *Expr
		var err error
		if p.peek().Kind != TokNewline && p.peek().Kind != TokEOF {
			e, err = p.parseExpr(1)
		}
		return &Stmt{Kind: "return", Expr: e, Line: t.Line}, err
	case "berhenti":
		p.next()
		return &Stmt{Kind: "break", Line: t.Line}, nil
	case "lanjut":
		p.next()
		return &Stmt{Kind: "continue", Line: t.Line}, nil
	case "pilih":
		return p.parseSwitch()
	case "coba":
		return p.parseTry()
	case "gagal":
		p.next()
		e, err := p.parseExpr(1)
		return &Stmt{Kind: "fail", Expr: e, Line: t.Line}, err
	case "objek":
		return p.parseObject()
	case "tutup", "akhir":
		return nil, diag(t, "penutup blok tidak memiliki pembuka yang cocok")
	}
	// Penugasan umum: nama = nilai atau nama[indeks] = nilai.
	start := p.pos
	left, err := p.parseExpr(1)
	if err != nil {
		return nil, err
	}
	if p.match(TokEqual) {
		right, e := p.parseExpr(1)
		if e != nil {
			return nil, e
		}
		return &Stmt{Kind: "set", Expr: left, Expr2: right, Line: t.Line}, nil
	}
	if left != nil && left.Kind == "call" {
		return &Stmt{Kind: "expression", Expr: left, Line: t.Line}, nil
	}
	if p.pos == start {
		return nil, diag(t, fmt.Sprintf("pernyataan tidak dikenal %q", t.Text))
	}
	return nil, diag(t, "ekspresi berdiri sendiri bukan pernyataan yang sah")
}

func (p *Parser) parseIf() (*Stmt, error) {
	t := p.next()
	cond, err := p.parseExpr(1)
	if err != nil {
		return nil, err
	}
	p.endLine()
	body, err := p.parseBlock(map[string]bool{"lainnya": true, "tutup": true})
	if err != nil {
		return nil, err
	}
	n := &Stmt{Kind: "if", Expr: cond, Body: body, Line: t.Line}
	current := n
	for p.is("lainnya") {
		p.next()
		if p.is("jika") {
			fake := p.next()
			c, e := p.parseExpr(1)
			if e != nil {
				return nil, e
			}
			p.endLine()
			b, e := p.parseBlock(map[string]bool{"lainnya": true, "tutup": true})
			if e != nil {
				return nil, e
			}
			child := &Stmt{Kind: "if", Expr: c, Body: b, Line: fake.Line}
			current.Else = []*Stmt{child}
			current = child
			continue
		}
		p.endLine()
		current.Else, err = p.parseBlock(map[string]bool{"tutup": true})
		if err != nil {
			return nil, err
		}
		break
	}
	if !p.is("tutup") {
		return nil, diag(p.peek(), "blok jika harus ditutup dengan 'tutup jika'")
	}
	p.next()
	if !p.is("jika") {
		return nil, diag(p.peek(), "blok harus ditutup dengan 'tutup jika'")
	}
	p.next()
	p.endLine()
	return n, nil
}

func (p *Parser) parseWhile() (*Stmt, error) {
	t := p.next()
	cond, err := p.parseExpr(1)
	if err != nil {
		return nil, err
	}
	p.endLine()
	body, err := p.parseBlock(map[string]bool{"tutup": true})
	if err != nil {
		return nil, err
	}
	if !p.is("tutup") {
		return nil, diag(p.peek(), "blok selama harus ditutup dengan 'tutup selama'")
	}
	p.next()
	if !p.is("selama") {
		return nil, diag(p.peek(), "blok harus ditutup dengan 'tutup selama'")
	}
	p.next()
	p.endLine()
	return &Stmt{Kind: "while", Expr: cond, Body: body, Line: t.Line}, nil
}

func (p *Parser) parseRangeLoop() (*Stmt, error) {
	t := p.next()
	name := p.expectIdent("nama pencacah ulang")
	if name.Text == "" {
		return nil, diag(p.peek(), "nama pencacah diperlukan")
	}
	if !p.is("dari") {
		return nil, diag(p.peek(), "ulang memerlukan kata 'dari'")
	}
	p.next()
	start, err := p.parseExpr(1)
	if err != nil {
		return nil, err
	}
	if !p.is("sampai") {
		return nil, diag(p.peek(), "ulang memerlukan kata 'sampai'")
	}
	p.next()
	end, err := p.parseExpr(1)
	if err != nil {
		return nil, err
	}
	p.endLine()
	body, err := p.parseBlock(map[string]bool{"tutup": true})
	if err != nil {
		return nil, err
	}
	if !p.is("tutup") {
		return nil, diag(p.peek(), "blok ulang harus ditutup dengan 'tutup'")
	}
	p.next()
	if p.is("ulang") {
		p.next()
	}
	p.endLine()
	return &Stmt{Kind: "range", Name: name.Text, Expr: start, Expr2: end, Body: body, Line: t.Line}, nil
}

func (p *Parser) parseFunction(forward bool) (*Stmt, error) {
	t := p.next()
	first := p.expectIdent("nama atau tipe fungsi")
	if first.Text == "" {
		return nil, diag(p.peek(), "nama fungsi diperlukan")
	}
	name := first.Text
	// Bentuk dengan tipe hasil: fungsi teks salam(teks nama)
	if p.peek().Kind == TokIdent && p.peekN(1).Kind == TokLParen {
		name = p.next().Text
	}
	if _, err := p.expect(TokLParen, "'('"); err != nil {
		return nil, err
	}
	var params []string
	for p.peek().Kind != TokRParen && p.peek().Kind != TokEOF {
		if p.peek().Kind != TokIdent {
			return nil, diag(p.peek(), "nama parameter diperlukan")
		}
		param := p.next().Text
		if (param == "teks" || param == "desimal") && p.peek().Kind == TokIdent {
			param = p.next().Text
		}
		params = append(params, param)
		if len(params) > 8 {
			return nil, diag(t, "fungsi menerima paling banyak delapan parameter")
		}
		if !p.match(TokComma) {
			break
		}
	}
	if _, err := p.expect(TokRParen, "')'"); err != nil {
		return nil, err
	}
	if forward {
		p.endLine()
		return &Stmt{Kind: "prototype", Name: name, Params: params, Line: t.Line}, nil
	}
	p.endLine()
	body, err := p.parseBlock(map[string]bool{"tutup": true})
	if err != nil {
		return nil, err
	}
	if !p.is("tutup") {
		return nil, diag(p.peek(), "fungsi harus ditutup dengan 'tutup fungsi'")
	}
	p.next()
	if !p.is("fungsi") {
		return nil, diag(p.peek(), "fungsi harus ditutup dengan 'tutup fungsi'")
	}
	p.next()
	p.endLine()
	return &Stmt{Kind: "function", Name: name, Params: params, Body: body, Line: t.Line}, nil
}

func (p *Parser) parseSwitch() (*Stmt, error) {
	t := p.next()
	value, err := p.parseExpr(1)
	if err != nil {
		return nil, err
	}
	p.endLine()
	n := &Stmt{Kind: "switch", Expr: value, Line: t.Line}
	for {
		p.skipLines()
		if p.is("tutup") {
			p.next()
			p.endLine()
			break
		}
		if p.peek().Kind == TokEOF {
			return nil, diag(p.peek(), "pilih belum ditutup dengan 'tutup'")
		}
		if p.is("selain") {
			p.next()
			if p.is("itu") {
				p.next()
			}
			p.endLine()
			body, e := p.parseBlock(map[string]bool{"tutup": true})
			if e != nil {
				return nil, e
			}
			n.Cases = append(n.Cases, Case{Else: true, Body: body})
			continue
		}
		if !p.is("kalau") {
			return nil, diag(p.peek(), "kasus pilih harus diawali 'kalau' atau 'selain itu'")
		}
		p.next()
		c := Case{}
		for {
			e, x := p.parseExpr(1)
			if x != nil {
				return nil, x
			}
			c.Values = append(c.Values, e)
			if !p.match(TokComma) {
				break
			}
		}
		p.endLine()
		c.Body, err = p.parseBlock(map[string]bool{"kalau": true, "selain": true, "tutup": true})
		if err != nil {
			return nil, err
		}
		n.Cases = append(n.Cases, c)
	}
	return n, nil
}

func (p *Parser) parseTry() (*Stmt, error) {
	t := p.next()
	p.endLine()
	body, err := p.parseBlock(map[string]bool{"kalau_gagal": true})
	if err != nil {
		return nil, err
	}
	if !p.is("kalau_gagal") {
		return nil, diag(p.peek(), "coba memerlukan 'kalau_gagal'")
	}
	p.next()
	name := p.expectIdent("nama variabel kode kegagalan")
	p.endLine()
	catch, err := p.parseBlock(map[string]bool{"tutup": true})
	if err != nil {
		return nil, err
	}
	if !p.is("tutup") {
		return nil, diag(p.peek(), "blok coba harus ditutup dengan 'tutup'")
	}
	p.next()
	p.endLine()
	return &Stmt{Kind: "try", Name: name.Text, Body: body, Else: catch, Line: t.Line}, nil
}

func (p *Parser) parseObject() (*Stmt, error) {
	t := p.next()
	name := p.expectIdent("nama objek")
	if name.Text == "" {
		return nil, diag(p.peek(), "nama objek diperlukan")
	}
	n := &Stmt{Kind: "object", Name: name.Text, Props: map[string]*Expr{}, Line: t.Line}
	for p.peek().Kind != TokNewline && p.peek().Kind != TokEOF {
		key := p.expectIdent("nama sifat objek")
		if key.Text == "" {
			return nil, diag(p.peek(), "nama sifat objek diperlukan")
		}
		if _, err := p.expect(TokEqual, "'='"); err != nil {
			return nil, err
		}
		v, err := p.parseExpr(1)
		if err != nil {
			return nil, err
		}
		n.Props[key.Text] = v
	}
	return n, nil
}

func (p *Parser) parseExpr(min int) (*Expr, error) {
	left, err := p.parsePrefix()
	if err != nil {
		return nil, err
	}
	for {
		prec, op, width := p.binaryOperator()
		if prec < min || prec == 0 {
			break
		}
		for i := 0; i < width; i++ {
			p.next()
		}
		right, e := p.parseExpr(prec + 1)
		if e != nil {
			return nil, e
		}
		left = &Expr{Kind: "binary", Text: op, Left: left, Right: right, Line: left.Line}
	}
	return left, nil
}

func (p *Parser) parsePrefix() (*Expr, error) {
	t := p.next()
	switch t.Kind {
	case TokNumber:
		base := 10
		if strings.HasPrefix(t.Text, "0x") || strings.HasPrefix(t.Text, "0X") || strings.HasPrefix(t.Text, "0b") || strings.HasPrefix(t.Text, "0B") || strings.HasPrefix(t.Text, "0o") || strings.HasPrefix(t.Text, "0O") {
			base = 0
		}
		if v, err := strconv.ParseInt(t.Text, base, 64); err == nil {
			return &Expr{Kind: "number", Number: float64(v), Integer: true, Line: t.Line}, nil
		}
		v, err := strconv.ParseFloat(t.Text, 64)
		if err != nil {
			return nil, diag(t, "angka tidak sah")
		}
		return &Expr{Kind: "number", Number: v, Line: t.Line}, nil
	case TokString:
		return &Expr{Kind: "string", Text: t.Text, Line: t.Line}, nil
	case TokMinus:
		x, err := p.parseExpr(6)
		return &Expr{Kind: "unary", Text: "-", Left: x, Line: t.Line}, err
	case TokBang:
		x, err := p.parseExpr(6)
		return &Expr{Kind: "unary", Text: "bukan", Left: x, Line: t.Line}, err
	case TokLParen:
		x, err := p.parseExpr(1)
		if err != nil {
			return nil, err
		}
		if _, e := p.expect(TokRParen, "')'"); e != nil {
			return nil, e
		}
		return x, nil
	case TokLBracket:
		var items []*Expr
		for p.peek().Kind != TokRBracket && p.peek().Kind != TokEOF {
			x, e := p.parseExpr(1)
			if e != nil {
				return nil, e
			}
			items = append(items, x)
			if !p.match(TokComma) {
				break
			}
		}
		if _, e := p.expect(TokRBracket, "']'"); e != nil {
			return nil, e
		}
		return &Expr{Kind: "array", Items: items, Line: t.Line}, nil
	case TokIdent:
		if t.Text == "bukan" {
			x, e := p.parseExpr(6)
			return &Expr{Kind: "unary", Text: "bukan", Left: x, Line: t.Line}, e
		}
		if t.Text == "benar" || t.Text == "salah" {
			return &Expr{Kind: "bool", Bool: t.Text == "benar", Line: t.Line}, nil
		}
		if t.Text == "jalankan" {
			fnName := p.expectIdent("nama fungsi yang dijalankan")
			if fnName.Text == "" {
				return nil, diag(p.peek(), "nama fungsi yang dijalankan diperlukan")
			}
			fn := &Expr{Kind: "name", Name: fnName.Text, Line: fnName.Line}
			var args []*Expr
			if p.match(TokLParen) {
				for p.peek().Kind != TokRParen && p.peek().Kind != TokEOF {
					a, e := p.parseExpr(1)
					if e != nil {
						return nil, e
					}
					args = append(args, a)
					if !p.match(TokComma) {
						break
					}
				}
				if _, e := p.expect(TokRParen, "')'"); e != nil {
					return nil, e
				}
			}
			return &Expr{Kind: "invoke", Left: fn, Args: args, Line: t.Line}, nil
		}
		if t.Text == "ambil_fungsi" {
			name := p.expectIdent("nama fungsi")
			if name.Text == "" {
				return nil, diag(p.peek(), "nama fungsi diperlukan")
			}
			return &Expr{Kind: "call", Name: "ambil_fungsi", Args: []*Expr{{Kind: "string", Text: name.Text, Line: name.Line}}, Line: t.Line}, nil
		}
		name := t.Text
		for p.match(TokDot) {
			part := p.expectIdent("bagian nama berkualifikasi")
			if part.Text == "" {
				return nil, diag(p.peek(), "nama setelah titik diperlukan")
			}
			name += "." + part.Text
		}
		// Bentuk API lama/standar: standar.layar cetak(...)
		if stringsHasPrefix(name, "standar.") && p.peek().Kind == TokIdent && p.peekN(1).Kind == TokLParen {
			name += "." + p.next().Text
		}
		// Panggilan fungsi.
		if p.match(TokLParen) {
			var args []*Expr
			for p.peek().Kind != TokRParen && p.peek().Kind != TokEOF {
				a, e := p.parseExpr(1)
				if e != nil {
					return nil, e
				}
				args = append(args, a)
				if !p.match(TokComma) {
					break
				}
			}
			if _, e := p.expect(TokRParen, "')'"); e != nil {
				return nil, e
			}
			return p.parsePostfix(&Expr{Kind: "call", Name: name, Args: args, Line: t.Line})
		}
		return p.parsePostfix(&Expr{Kind: "name", Name: name, Line: t.Line})
	default:
		return nil, diag(t, "ekspresi tidak dimulai dengan nilai yang sah")
	}
}

func (p *Parser) parsePostfix(x *Expr) (*Expr, error) {
	for {
		if p.match(TokLBracket) {
			idx, e := p.parseExpr(1)
			if e != nil {
				return nil, e
			}
			if _, e = p.expect(TokRBracket, "']'"); e != nil {
				return nil, e
			}
			x = &Expr{Kind: "index", Left: x, Right: idx, Line: x.Line}
			continue
		}
		if p.match(TokDot) {
			field := p.expectIdent("nama sifat")
			if field.Text == "" {
				return nil, diag(p.peek(), "nama sifat diperlukan")
			}
			x = &Expr{Kind: "member", Left: x, Text: field.Text, Line: x.Line}
			continue
		}
		break
	}
	return x, nil
}

func (p *Parser) binaryOperator() (int, string, int) {
	t := p.peek()
	n := p.peekN(1)
	if t.Kind == TokIdent {
		switch t.Text {
		case "atau":
			return 1, "atau", 1
		case "dan":
			return 2, "dan", 1
		case "lebih":
			if n.Text == "dari" {
				return 3, "lebih dari", 2
			}
		case "kurang":
			if n.Text == "dari" {
				return 3, "kurang dari", 2
			}
		case "sama":
			if n.Text == "dengan" {
				return 3, "sama dengan", 2
			}
		case "bukan":
			return 3, "bukan", 1
		case "serupa", "hampir", "persis":
			return 3, t.Text, 1
		case "bitatau":
			return 3, "bitatau", 1
		case "bitxor":
			return 3, "bitxor", 1
		case "bitdan":
			return 4, "bitdan", 1
		case "geserkiri", "geserkanan":
			return 4, t.Text, 1
		}
	}
	switch t.Kind {
	case TokPlus:
		return 4, "+", 1
	case TokMinus:
		return 4, "-", 1
	case TokStar:
		return 5, "*", 1
	case TokSlash:
		return 5, "/", 1
	case TokPercent:
		return 5, "%", 1
	case TokLess:
		return 3, "kurang dari", 1
	case TokGreater:
		return 3, "lebih dari", 1
	}
	return 0, "", 0
}

func (p *Parser) expect(kind TokenKind, what string) (Token, error) {
	t := p.peek()
	if t.Kind != kind {
		return t, diag(t, "mengharapkan "+what)
	}
	return p.next(), nil
}
func (p *Parser) expectIdent(what string) Token {
	t := p.peek()
	if t.Kind != TokIdent {
		return Token{Text: "", Line: t.Line, Column: t.Column, File: t.File}
	}
	return p.next()
}
func (p *Parser) match(k TokenKind) bool {
	if p.peek().Kind == k {
		p.next()
		return true
	}
	return false
}
func (p *Parser) is(s string) bool { return p.peek().Text == s }
func (p *Parser) next() Token {
	t := p.peek()
	if p.pos < len(p.tokens)-1 {
		p.pos++
	}
	return t
}
func (p *Parser) peek() Token {
	if p.pos >= len(p.tokens) {
		return Token{Kind: TokEOF, Text: "<akhir>"}
	}
	return p.tokens[p.pos]
}
func (p *Parser) peekN(n int) Token {
	i := p.pos + n
	if i >= len(p.tokens) {
		return Token{Kind: TokEOF, Text: "<akhir>"}
	}
	return p.tokens[i]
}
func (p *Parser) skipLines() {
	for p.peek().Kind == TokNewline {
		p.next()
	}
}
func (p *Parser) endLine() {
	for p.peek().Kind != TokNewline && p.peek().Kind != TokEOF {
		p.next()
	}
	p.skipLines()
}
func stringsHasPrefix(s, prefix string) bool {
	return len(s) >= len(prefix) && s[:len(prefix)] == prefix
}
