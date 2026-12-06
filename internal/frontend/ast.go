package frontend

type Program struct {
	Name string  `json:"name,omitempty"`
	Body []*Stmt `json:"body"`
}

type Stmt struct {
	Kind   string           `json:"kind"`
	Name   string           `json:"name,omitempty"`
	Type   string           `json:"type,omitempty"`
	Expr   *Expr            `json:"expr,omitempty"`
	Expr2  *Expr            `json:"expr2,omitempty"`
	Body   []*Stmt          `json:"body,omitempty"`
	Else   []*Stmt          `json:"else,omitempty"`
	Params []string         `json:"params,omitempty"`
	Cases  []Case           `json:"cases,omitempty"`
	Line   int              `json:"line,omitempty"`
	Props  map[string]*Expr `json:"props,omitempty"`
}

type Case struct {
	Values []*Expr `json:"values,omitempty"`
	Else   bool    `json:"else,omitempty"`
	Body   []*Stmt `json:"body"`
}

type Expr struct {
	Kind    string  `json:"kind"`
	Text    string  `json:"text,omitempty"`
	Number  float64 `json:"number,omitempty"`
	Integer bool    `json:"integer,omitempty"`
	Bool    bool    `json:"bool,omitempty"`
	Name    string  `json:"name,omitempty"`
	Left    *Expr   `json:"left,omitempty"`
	Right   *Expr   `json:"right,omitempty"`
	Args    []*Expr `json:"args,omitempty"`
	Items   []*Expr `json:"items,omitempty"`
	Line    int     `json:"line,omitempty"`
}
