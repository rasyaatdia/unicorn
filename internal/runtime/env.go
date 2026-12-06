package runtime

type Env struct {
	values    map[string]any
	constants map[string]bool
	parent    *Env
}

func NewEnv(parent *Env) *Env {
	return &Env{values: map[string]any{}, constants: map[string]bool{}, parent: parent}
}
func (e *Env) Define(name string, v any, constant bool) {
	e.values[name] = v
	if constant {
		e.constants[name] = true
	}
}
func (e *Env) Get(name string) (any, bool) {
	if v, ok := e.values[name]; ok {
		return v, true
	}
	if e.parent != nil {
		return e.parent.Get(name)
	}
	return nil, false
}
func (e *Env) Set(name string, v any) error {
	if _, ok := e.values[name]; ok {
		if e.constants[name] {
			return langError{code: 2, msg: "konstanta " + name + " tidak dapat diubah"}
		}
		e.values[name] = v
		return nil
	}
	if e.parent != nil {
		if _, ok := e.parent.Get(name); ok {
			return e.parent.Set(name, v)
		}
	}
	return langError{code: 3, msg: "variabel " + name + " belum dibuat"}
}

type langError struct {
	code int64
	msg  string
}

func (e langError) Error() string { return e.msg }

func (f Flow) Error() string { return f.kind }
