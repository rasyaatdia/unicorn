package frontend

import "fmt"

type Diagnostic struct {
	File    string
	Line    int
	Column  int
	Message string
}

func (d Diagnostic) Error() string {
	where := d.File
	if where == "" {
		where = "<sumber>"
	}
	if d.Line > 0 {
		where = fmt.Sprintf("%s:%d:%d", where, d.Line, d.Column)
	}
	return fmt.Sprintf("%s: %s", where, d.Message)
}

func diag(t Token, message string) error {
	return Diagnostic{File: t.File, Line: t.Line, Column: t.Column, Message: message}
}
