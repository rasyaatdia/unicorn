package frontend

type TokenKind int

const (
	TokEOF TokenKind = iota
	TokNewline
	TokIdent
	TokNumber
	TokString
	TokLParen
	TokRParen
	TokLBracket
	TokRBracket
	TokComma
	TokDot
	TokEqual
	TokPlus
	TokMinus
	TokStar
	TokSlash
	TokPercent
	TokBang
	TokLess
	TokGreater
)

type Token struct {
	Kind   TokenKind `json:"kind"`
	Text   string    `json:"text"`
	Line   int       `json:"line"`
	Column int       `json:"column"`
	File   string    `json:"file,omitempty"`
}

func (t Token) Is(s string) bool { return t.Text == s }
