package runtime

import (
	"bufio"
	"crypto/sha256"
	"encoding/hex"
	"errors"
	"fmt"
	"hash/fnv"
	"math"
	"os"
	"path/filepath"
	"strconv"
	"strings"
	"time"
	"unicode/utf8"

	"unicorn26/internal/frontend"
)

type builtin func([]any) (any, error)
type Function struct {
	node    *frontend.Stmt
	closure *Env
}
type Flow struct {
	kind  string
	value any
}
type Runtime struct {
	Global    *Env
	builtins  map[string]builtin
	callDepth int
	maxLoop   int
	stdin     *bufio.Reader
}

func New() *Runtime {
	r := &Runtime{Global: NewEnv(nil), builtins: map[string]builtin{}, maxLoop: 10_000_000, stdin: bufio.NewReader(os.Stdin)}
	r.registerBuiltins()
	return r
}
func (r *Runtime) Run(p *frontend.Program) error {
	_, err := r.execBlock(p.Body, r.Global)
	if f, ok := err.(Flow); ok && f.kind == "return" {
		return nil
	}
	if f, ok := err.(Flow); ok && f.kind != "" {
		return fmt.Errorf("kontrol %s tidak berada di tempat yang sah", f.kind)
	}
	return err
}

func (r *Runtime) execBlock(body []*frontend.Stmt, env *Env) (any, error) {
	var last any = int64(0)
	for _, s := range body {
		v, err := r.execStmt(s, env)
		if err != nil {
			return nil, err
		}
		if f, ok := v.(Flow); ok {
			return nil, f
		}
		last = v
	}
	return last, nil
}
func (r *Runtime) execStmt(s *frontend.Stmt, env *Env) (any, error) {
	if s == nil {
		return int64(0), nil
	}
	switch s.Kind {
	case "define", "const", "typed_define":
		v, err := r.eval(s.Expr, env)
		if err != nil {
			return nil, err
		}
		if s.Kind == "typed_define" {
			v, err = castType(v, s.Type)
			if err != nil {
				return nil, err
			}
		}
		if _, exists := env.values[s.Name]; exists {
			return nil, langError{3, "variabel " + s.Name + " sudah dibuat pada lingkup ini"}
		}
		env.Define(s.Name, v, s.Kind == "const")
		return v, nil
	case "assign":
		v, err := r.eval(s.Expr, env)
		if err != nil {
			return nil, err
		}
		if err = env.Set(s.Name, v); err != nil {
			return nil, err
		}
		return v, nil
	case "set":
		v, err := r.eval(s.Expr2, env)
		if err != nil {
			return nil, err
		}
		if err = r.assignExpr(s.Expr, v, env); err != nil {
			return nil, err
		}
		return v, nil
	case "print":
		v, err := r.eval(s.Expr, env)
		if err != nil {
			return nil, err
		}
		fmt.Println(display(v))
		return v, nil
	case "expression":
		return r.eval(s.Expr, env)
	case "if":
		c, err := r.eval(s.Expr, env)
		if err != nil {
			return nil, err
		}
		if truthy(c) {
			return r.execBlock(s.Body, NewEnv(env))
		}
		return r.execBlock(s.Else, NewEnv(env))
	case "while":
		for i := 0; i < r.maxLoop; i++ {
			c, err := r.eval(s.Expr, env)
			if err != nil {
				return nil, err
			}
			if !truthy(c) {
				return int64(0), nil
			}
			v, e := r.execBlock(s.Body, NewEnv(env))
			if e != nil {
				if f, ok := e.(Flow); ok {
					switch f.kind {
					case "break":
						return int64(0), nil
					case "continue":
						continue
					default:
						return nil, f
					}
				}
				return nil, e
			}
			if f, ok := v.(Flow); ok {
				switch f.kind {
				case "break":
					return int64(0), nil
				case "continue":
					continue
				default:
					return nil, f
				}
			}
		}
		return nil, langError{9, "batas pengaman perulangan terlampaui"}
	case "range":
		start, err := r.eval(s.Expr, env)
		if err != nil {
			return nil, err
		}
		end, err := r.eval(s.Expr2, env)
		if err != nil {
			return nil, err
		}
		a, e := toInt(start)
		if e != nil {
			return nil, e
		}
		b, e := toInt(end)
		if e != nil {
			return nil, e
		}
		step := int64(1)
		if a > b {
			step = -1
		}
		for i := a; ; i += step {
			iteration := NewEnv(env)
			iteration.Define(s.Name, i, false)
			v, x := r.execBlock(s.Body, iteration)
			if x != nil {
				if f, ok := x.(Flow); ok {
					if f.kind == "break" {
						break
					}
					if f.kind == "continue" {
						if i == b {
							break
						}
						continue
					}
					return nil, f
				}
				return nil, x
			}
			if f, ok := v.(Flow); ok {
				if f.kind == "break" {
					break
				}
				if f.kind != "continue" {
					return nil, f
				}
			}
			if i == b {
				break
			}
			if step > 0 && i > b || step < 0 && i < b {
				break
			}
		}
		return int64(0), nil
	case "function":
		env.Define(s.Name, &Function{node: s, closure: env}, false)
		return int64(0), nil
	case "prototype":
		return int64(0), nil
	case "return":
		v := any(int64(0))
		var err error
		if s.Expr != nil {
			v, err = r.eval(s.Expr, env)
			if err != nil {
				return nil, err
			}
		}
		return Flow{kind: "return", value: v}, nil
	case "break":
		return Flow{kind: "break"}, nil
	case "continue":
		return Flow{kind: "continue"}, nil
	case "switch":
		v, err := r.eval(s.Expr, env)
		if err != nil {
			return nil, err
		}
		var fallback *frontend.Case
		for i := range s.Cases {
			c := &s.Cases[i]
			if c.Else {
				fallback = c
				continue
			}
			for _, ce := range c.Values {
				x, e := r.eval(ce, env)
				if e != nil {
					return nil, e
				}
				if equal(v, x) {
					return r.execBlock(c.Body, NewEnv(env))
				}
			}
		}
		if fallback != nil {
			return r.execBlock(fallback.Body, NewEnv(env))
		}
		return int64(0), nil
	case "try":
		_, err := r.execBlock(s.Body, NewEnv(env))
		if err == nil {
			return int64(0), nil
		}
		var le langError
		if errors.As(err, &le) {
			child := NewEnv(env)
			child.Define(s.Name, le.code, false)
			return r.execBlock(s.Else, child)
		}
		return nil, err
	case "fail":
		v, err := r.eval(s.Expr, env)
		if err != nil {
			return nil, err
		}
		n, e := toInt(v)
		if e != nil {
			return nil, e
		}
		return nil, langError{code: n, msg: fmt.Sprintf("program memicu kegagalan %d", n)}
	case "object":
		obj := map[string]any{}
		for k, e := range s.Props {
			v, err := r.eval(e, env)
			if err != nil {
				return nil, err
			}
			obj[k] = v
		}
		env.Define(s.Name, obj, false)
		return obj, nil
	default:
		return nil, fmt.Errorf("instruksi internal tidak dikenal: %s", s.Kind)
	}
}

// DefineIfSet memperbarui pencacah yang sudah ada atau membuatnya pada lingkup saat ini.
func (e *Env) DefineIfSet(name string, v any) {
	if _, ok := e.values[name]; ok {
		e.values[name] = v
		return
	}
	e.Define(name, v, false)
}

func (r *Runtime) assignExpr(target *frontend.Expr, value any, env *Env) error {
	if target == nil {
		return fmt.Errorf("tujuan penugasan kosong")
	}
	switch target.Kind {
	case "name":
		return env.Set(target.Name, value)
	case "index":
		base, err := r.eval(target.Left, env)
		if err != nil {
			return err
		}
		idx, err := r.eval(target.Right, env)
		if err != nil {
			return err
		}
		i, e := toInt(idx)
		if e != nil {
			return e
		}
		arr, ok := base.([]any)
		if !ok {
			return fmt.Errorf("nilai yang diindeks bukan larik")
		}
		if i < 0 || i >= int64(len(arr)) {
			return fmt.Errorf("indeks larik di luar batas: %d", i)
		}
		arr[i] = value
		return nil
	case "member":
		base, err := r.eval(target.Left, env)
		if err != nil {
			return err
		}
		m, ok := base.(map[string]any)
		if !ok {
			return fmt.Errorf("nilai bukan objek")
		}
		m[target.Text] = value
		return nil
	default:
		return fmt.Errorf("sisi kiri penugasan harus variabel, sifat objek, atau indeks larik")
	}
}

func (r *Runtime) eval(e *frontend.Expr, env *Env) (any, error) {
	if e == nil {
		return int64(0), nil
	}
	switch e.Kind {
	case "number":
		if e.Integer {
			return int64(e.Number), nil
		}
		return e.Number, nil
	case "string":
		return e.Text, nil
	case "bool":
		if e.Bool {
			return int64(1), nil
		}
		return int64(0), nil
	case "name":
		if v, ok := env.Get(e.Name); ok {
			return v, nil
		}
		if fn, ok := r.builtins[e.Name]; ok {
			return fn, nil
		}
		return nil, langError{3, "nama tidak dikenal: " + e.Name}
	case "array":
		a := make([]any, len(e.Items))
		for i, x := range e.Items {
			v, err := r.eval(x, env)
			if err != nil {
				return nil, err
			}
			a[i] = v
		}
		return a, nil
	case "index":
		b, err := r.eval(e.Left, env)
		if err != nil {
			return nil, err
		}
		ix, err := r.eval(e.Right, env)
		if err != nil {
			return nil, err
		}
		i, err := toInt(ix)
		if err != nil {
			return nil, err
		}
		switch v := b.(type) {
		case []any:
			if i < 0 || i >= int64(len(v)) {
				return nil, fmt.Errorf("indeks larik di luar batas: %d", i)
			}
			return v[i], nil
		case string:
			raw := []byte(v)
			if i < 0 || i >= int64(len(raw)) {
				return nil, fmt.Errorf("indeks teks di luar batas: %d", i)
			}
			return int64(raw[i]), nil
		default:
			return nil, fmt.Errorf("nilai bukan larik atau teks")
		}
	case "member":
		b, err := r.eval(e.Left, env)
		if err != nil {
			return nil, err
		}
		m, ok := b.(map[string]any)
		if !ok {
			return nil, fmt.Errorf("nilai bukan objek")
		}
		v, ok := m[e.Text]
		if !ok {
			return int64(0), nil
		}
		return v, nil
	case "unary":
		v, err := r.eval(e.Left, env)
		if err != nil {
			return nil, err
		}
		switch e.Text {
		case "-":
			if f, ok := asFloat(v); ok {
				if _, isInt := v.(int64); isInt {
					return -v.(int64), nil
				}
				return -f, nil
			}
			return nil, fmt.Errorf("operator minus membutuhkan angka")
		case "bukan":
			if truthy(v) {
				return int64(0), nil
			}
			return int64(1), nil
		}
	case "binary":
		left, err := r.eval(e.Left, env)
		if err != nil {
			return nil, err
		}
		if e.Text == "dan" && !truthy(left) {
			return int64(0), nil
		}
		if e.Text == "atau" && truthy(left) {
			return int64(1), nil
		}
		right, err := r.eval(e.Right, env)
		if err != nil {
			return nil, err
		}
		return binary(e.Text, left, right)
	case "call":
		args := make([]any, len(e.Args))
		for i, a := range e.Args {
			v, err := r.eval(a, env)
			if err != nil {
				return nil, err
			}
			args[i] = v
		}
		if e.Name == "ambil_fungsi" {
			if len(args) != 1 {
				return nil, fmt.Errorf("ambil_fungsi membutuhkan nama fungsi")
			}
			name := display(args[0])
			if v, ok := env.Get(name); ok {
				return v, nil
			}
			return nil, langError{3, "fungsi tidak ditemukan: " + name}
		}
		if fn, ok := r.builtins[e.Name]; ok {
			return fn(args)
		}
		if v, ok := env.Get(e.Name); ok {
			return r.callValue(v, args)
		}
		if strings.Contains(e.Name, ".") {
			return nil, langError{3, "fungsi pustaka belum tersedia: " + e.Name}
		}
		return nil, langError{3, "fungsi tidak dikenal: " + e.Name}
	case "invoke":
		fn, err := r.eval(e.Left, env)
		if err != nil {
			return nil, err
		}
		args := make([]any, len(e.Args))
		for i, a := range e.Args {
			v, x := r.eval(a, env)
			if x != nil {
				return nil, x
			}
			args[i] = v
		}
		return r.callValue(fn, args)
	}
	return nil, fmt.Errorf("ekspresi internal tidak dikenal: %s", e.Kind)
}

func (r *Runtime) callValue(v any, args []any) (any, error) {
	switch fn := v.(type) {
	case builtin:
		return fn(args)
	case *Function:
		if len(args) != len(fn.node.Params) {
			return nil, fmt.Errorf("fungsi %s memerlukan %d argumen, menerima %d", fn.node.Name, len(fn.node.Params), len(args))
		}
		if r.callDepth >= 256 {
			return nil, fmt.Errorf("kedalaman pemanggilan fungsi melebihi batas 256")
		}
		r.callDepth++
		defer func() { r.callDepth-- }()
		child := NewEnv(fn.closure)
		for i, n := range fn.node.Params {
			child.Define(n, args[i], false)
		}
		v, err := r.execBlock(fn.node.Body, child)
		if err != nil {
			if f, ok := err.(Flow); ok && f.kind == "return" {
				return f.value, nil
			}
			return nil, err
		}
		if f, ok := v.(Flow); ok && f.kind == "return" {
			return f.value, nil
		}
		return int64(0), nil
	default:
		return nil, fmt.Errorf("nilai bukan fungsi")
	}
}

func binary(op string, a, b any) (any, error) {
	switch op {
	case "+":
		if x, ok := a.(string); ok {
			return x + display(b), nil
		}
		if _, ok := b.(string); ok {
			return display(a) + display(b), nil
		}
		return numeric(a, b, func(x, y float64) float64 { return x + y }, func(x, y int64) int64 { return x + y })
	case "-":
		return numeric(a, b, func(x, y float64) float64 { return x - y }, func(x, y int64) int64 { return x - y })
	case "*":
		return numeric(a, b, func(x, y float64) float64 { return x * y }, func(x, y int64) int64 { return x * y })
	case "/":
		x, ok := asFloat(a)
		if !ok {
			return nil, fmt.Errorf("pembilang bukan angka")
		}
		y, ok := asFloat(b)
		if !ok || y == 0 {
			return nil, fmt.Errorf("pembagian dengan nol atau penyebut bukan angka")
		}
		if ai, aok := a.(int64); aok {
			if bi, bok := b.(int64); bok {
				return ai / bi, nil
			}
		}
		return x / y, nil
	case "%":
		x, e := toInt(a)
		if e != nil {
			return nil, e
		}
		y, e := toInt(b)
		if e != nil {
			return nil, e
		}
		if y == 0 {
			return nil, fmt.Errorf("sisa bagi dengan nol")
		}
		return x % y, nil
	case "lebih dari":
		return boolInt(compare(a, b) > 0), nil
	case "kurang dari":
		return boolInt(compare(a, b) < 0), nil
	case "sama dengan":
		return boolInt(equal(a, b)), nil
	case "bukan":
		return boolInt(!equal(a, b)), nil
	case "dan":
		return boolInt(truthy(a) && truthy(b)), nil
	case "atau":
		return boolInt(truthy(a) || truthy(b)), nil
	case "bitdan", "bitatau", "bitxor", "geserkiri", "geserkanan":
		x, e := toInt(a)
		if e != nil {
			return nil, e
		}
		y, e := toInt(b)
		if e != nil {
			return nil, e
		}
		switch op {
		case "bitdan":
			return x & y, nil
		case "bitatau":
			return x | y, nil
		case "bitxor":
			return x ^ y, nil
		case "geserkiri":
			return x << uint(y), nil
		default:
			return x >> uint(y), nil
		}
	case "serupa", "hampir", "persis":
		am, aok := a.(map[string]any)
		bm, bok := b.(map[string]any)
		if !aok || !bok {
			return int64(0), nil
		}
		switch op {
		case "serupa":
			av, a1 := am["jenis"]
			bv, b1 := bm["jenis"]
			return boolInt(a1 && b1 && equal(av, bv)), nil
		case "hampir":
			for k, v := range am {
				if w, ok := bm[k]; ok && equal(v, w) {
					return int64(1), nil
				}
			}
			return int64(0), nil
		case "persis":
			if len(am) != len(bm) {
				return int64(0), nil
			}
			for k, v := range am {
				if w, ok := bm[k]; !ok || !equal(v, w) {
					return int64(0), nil
				}
			}
			return int64(1), nil
		}
	}
	return nil, fmt.Errorf("operator tidak dikenal: %s", op)
}
func numeric(a, b any, ff func(float64, float64) float64, ii func(int64, int64) int64) (any, error) {
	if x, ok := a.(int64); ok {
		if y, ok := b.(int64); ok {
			return ii(x, y), nil
		}
	}
	x, ok := asFloat(a)
	if !ok {
		return nil, fmt.Errorf("nilai bukan angka")
	}
	y, ok := asFloat(b)
	if !ok {
		return nil, fmt.Errorf("nilai bukan angka")
	}
	return ff(x, y), nil
}
func asFloat(v any) (float64, bool) {
	switch x := v.(type) {
	case int64:
		return float64(x), true
	case int:
		return float64(x), true
	case float64:
		return x, true
	case float32:
		return float64(x), true
	}
	return 0, false
}
func toInt(v any) (int64, error) {
	switch x := v.(type) {
	case int64:
		return x, nil
	case int:
		return int64(x), nil
	case float64:
		return int64(x), nil
	case string:
		n, e := strconv.ParseInt(strings.TrimSpace(x), 10, 64)
		return n, e
	}
	return 0, fmt.Errorf("nilai bukan bilangan bulat")
}
func truthy(v any) bool {
	switch x := v.(type) {
	case nil:
		return false
	case bool:
		return x
	case int64:
		return x != 0
	case int:
		return x != 0
	case float64:
		return x != 0
	case string:
		return x != ""
	case []any:
		return len(x) > 0
	}
	return true
}
func compare(a, b any) int {
	if x, ok := asFloat(a); ok {
		if y, ok := asFloat(b); ok {
			if x < y {
				return -1
			}
			if x > y {
				return 1
			}
			return 0
		}
	}
	sa, sb := display(a), display(b)
	if sa < sb {
		return -1
	}
	if sa > sb {
		return 1
	}
	return 0
}
func equal(a, b any) bool {
	if x, ok := asFloat(a); ok {
		if y, ok := asFloat(b); ok {
			return x == y
		}
	}
	switch x := a.(type) {
	case string:
		y, ok := b.(string)
		return ok && x == y
	case []any:
		y, ok := b.([]any)
		if !ok || len(x) != len(y) {
			return false
		}
		for i := range x {
			if !equal(x[i], y[i]) {
				return false
			}
		}
		return true
	case map[string]any:
		y, ok := b.(map[string]any)
		if !ok || len(x) != len(y) {
			return false
		}
		for k, v := range x {
			w, ok := y[k]
			if !ok || !equal(v, w) {
				return false
			}
		}
		return true
	}
	return a == b
}
func boolInt(v bool) int64 {
	if v {
		return 1
	}
	return 0
}
func display(v any) string {
	switch x := v.(type) {
	case nil:
		return "0"
	case int64:
		return strconv.FormatInt(x, 10)
	case int:
		return strconv.Itoa(x)
	case float64:
		return strconv.FormatFloat(x, 'f', -1, 64)
	case string:
		return x
	case []any:
		parts := make([]string, len(x))
		for i, v := range x {
			parts[i] = display(v)
		}
		return "[" + strings.Join(parts, ", ") + "]"
	case map[string]any:
		return "[objek]"
	case *Function:
		return "[fungsi]"
	case builtin:
		return "[fungsi-bawaan]"
	}
	return fmt.Sprint(v)
}
func castType(v any, t string) (any, error) {
	switch t {
	case "teks":
		return display(v), nil
	case "desimal":
		f, ok := asFloat(v)
		if !ok {
			return nil, fmt.Errorf("nilai tidak dapat diubah ke desimal")
		}
		return f, nil
	}
	return v, nil
}
func absI(n int64) int64 {
	if n < 0 {
		return -n
	}
	return n
}
func terbilangID(n int64) string {
	kata := []string{"nol", "satu", "dua", "tiga", "empat", "lima", "enam", "tujuh", "delapan", "sembilan", "sepuluh", "sebelas"}
	var sebut func(int64) string
	sebut = func(v int64) string {
		switch {
		case v < 0:
			return "minus " + sebut(-v)
		case v < 12:
			return kata[v]
		case v < 20:
			return sebut(v-10) + " belas"
		case v < 100:
			return sebut(v/10) + " puluh" + suffix(sebut(v%10))
		case v < 200:
			if v == 100 {
				return "seratus"
			}
			return "seratus " + sebut(v-100)
		case v < 1000:
			return sebut(v/100) + " ratus" + suffix(sebut(v%100))
		case v < 2000:
			if v == 1000 {
				return "seribu"
			}
			return "seribu " + sebut(v-1000)
		case v < 1_000_000:
			return sebut(v/1000) + " ribu" + suffix(sebut(v%1000))
		case v < 1_000_000_000:
			return sebut(v/1_000_000) + " juta" + suffix(sebut(v%1_000_000))
		default:
			return strconv.FormatInt(v, 10)
		}
	}
	return sebut(n)
}
func suffix(s string) string {
	if s == "nol" || s == "" {
		return ""
	}
	return " " + s
}

func dataSlice(args []any) ([]any, error) {
	if len(args) == 0 {
		return nil, fmt.Errorf("data larik diperlukan")
	}
	v, ok := args[0].([]any)
	if !ok {
		return nil, fmt.Errorf("argumen pertama harus larik")
	}
	if len(args) > 1 {
		n, e := toInt(args[1])
		if e == nil && n >= 0 && n < int64(len(v)) {
			v = v[:n]
		}
	}
	return v, nil
}
func padText(args []any, right bool) (any, error) {
	if len(args) != 2 {
		return nil, fmt.Errorf("fungsi rata membutuhkan teks dan lebar")
	}
	s := display(args[0])
	n, e := toInt(args[1])
	if e != nil {
		return nil, e
	}
	if n < 0 || n > 100000 {
		return nil, fmt.Errorf("lebar teks di luar batas")
	}
	if int64(len(s)) >= n {
		return s, nil
	}
	pad := strings.Repeat(" ", int(n)-len(s))
	if right {
		return pad + s, nil
	}
	return s + pad, nil
}

func (r *Runtime) registerBuiltins() {
	reg := func(names []string, fn builtin) {
		for _, n := range names {
			r.builtins[n] = fn
		}
	}
	reg([]string{"cetak", "standar.layar.cetak"}, func(a []any) (any, error) {
		if len(a) != 1 {
			return nil, fmt.Errorf("cetak membutuhkan satu argumen")
		}
		fmt.Println(display(a[0]))
		return a[0], nil
	})
	reg([]string{"tulis", "standar.layar.tulis", "tulis_angka", "standar.layar.tulis_angka"}, func(a []any) (any, error) {
		if len(a) != 1 {
			return nil, fmt.Errorf("tulis membutuhkan satu argumen")
		}
		fmt.Print(display(a[0]))
		return a[0], nil
	})
	reg([]string{"baris_baru", "standar.layar.baris_baru"}, func(a []any) (any, error) { fmt.Println(); return int64(0), nil })
	reg([]string{"panjang", "standar.teks.panjang"}, func(a []any) (any, error) {
		if len(a) != 1 {
			return nil, fmt.Errorf("panjang membutuhkan satu argumen")
		}
		switch v := a[0].(type) {
		case string:
			return int64(len([]byte(v))), nil
		case []any:
			return int64(len(v)), nil
		}
		return nil, fmt.Errorf("panjang menerima teks atau larik")
	})
	reg([]string{"teks_sama", "standar.teks.teks_sama"}, func(a []any) (any, error) {
		if len(a) != 2 {
			return nil, fmt.Errorf("teks_sama membutuhkan dua argumen")
		}
		return boolInt(display(a[0]) == display(a[1])), nil
	})
	reg([]string{"potong", "standar.teks.potong"}, func(a []any) (any, error) {
		if len(a) != 3 {
			return nil, fmt.Errorf("potong membutuhkan teks, awal, dan panjang")
		}
		s := display(a[0])
		i, _ := toInt(a[1])
		n, _ := toInt(a[2])
		if i < 0 {
			i = 0
		}
		if i > int64(len(s)) {
			i = int64(len(s))
		}
		if n < 0 {
			n = 0
		}
		// Slice the string directly: Go string slicing is byte-indexed like the
		// previous []byte conversion, but it does not allocate/copy the full text.
		// Subtract before adding so a very large n cannot overflow int64.
		remaining := int64(len(s)) - i
		end := int64(len(s))
		if n < remaining {
			end = i + n
		}
		return s[int(i):int(end)], nil
	})
	reg([]string{"cari", "standar.teks.cari"}, func(a []any) (any, error) {
		if len(a) != 2 {
			return nil, fmt.Errorf("cari membutuhkan dua argumen")
		}
		return int64(strings.Index(display(a[0]), display(a[1]))), nil
	})
	reg([]string{"angka_ke_teks", "standar.teks.angka_ke_teks"}, func(a []any) (any, error) {
		if len(a) != 1 {
			return nil, fmt.Errorf("angka_ke_teks membutuhkan satu argumen")
		}
		return display(a[0]), nil
	})
	reg([]string{"teks_ke_angka", "standar.teks.teks_ke_angka"}, func(a []any) (any, error) {
		if len(a) != 1 {
			return nil, fmt.Errorf("teks_ke_angka membutuhkan satu argumen")
		}
		v, e := strconv.ParseInt(strings.TrimSpace(display(a[0])), 10, 64)
		if e != nil {
			return int64(0), nil
		}
		return v, nil
	})
	reg([]string{"ganti_baris", "standar.teks.ganti_baris"}, func(a []any) (any, error) {
		if len(a) != 1 {
			return nil, fmt.Errorf("ganti_baris membutuhkan teks")
		}
		s := display(a[0])
		s = strings.ReplaceAll(s, "\r\n", "\n")
		s = strings.ReplaceAll(s, "\r", "\n")
		return s, nil
	})
	reg([]string{"huruf_dari_kode"}, func(a []any) (any, error) {
		if len(a) != 1 {
			return nil, fmt.Errorf("huruf_dari_kode membutuhkan satu argumen")
		}
		n, err := toInt(a[0])
		if err != nil {
			return nil, fmt.Errorf("kode Unicode harus berupa bilangan bulat")
		}
		if n < 0 || n > 0x10FFFF || n >= 0xD800 && n <= 0xDFFF {
			return nil, fmt.Errorf("kode Unicode bukan nilai skalar yang sah")
		}
		return string(rune(n)), nil
	})
	reg([]string{"kode_huruf"}, func(a []any) (any, error) {
		if len(a) != 1 {
			return nil, fmt.Errorf("kode_huruf membutuhkan satu argumen")
		}
		s := display(a[0])
		r, size := utf8.DecodeRuneInString(s)
		if size == 0 || r == utf8.RuneError && size == 1 || size != len(s) {
			return int64(-1), nil
		}
		return int64(r), nil
	})
	reg([]string{"kutip", "standar.teks.kutip"}, func(a []any) (any, error) {
		if len(a) != 1 {
			return nil, fmt.Errorf("kutip membutuhkan teks")
		}
		return strconv.Quote(display(a[0])), nil
	})
	reg([]string{"larik", "larik_desimal", "standar.larik.baru"}, func(a []any) (any, error) {
		if len(a) != 1 {
			return nil, fmt.Errorf("larik membutuhkan satu argumen")
		}
		n, e := toInt(a[0])
		if e != nil {
			return nil, e
		}
		if n < 0 || n > 10_000_000 {
			return nil, fmt.Errorf("ukuran larik tidak masuk batas")
		}
		v := make([]any, int(n))
		for i := range v {
			v[i] = int64(0)
		}
		return v, nil
	})
	reg([]string{"jadi_desimal"}, func(a []any) (any, error) {
		if len(a) != 1 {
			return nil, fmt.Errorf("jadi_desimal membutuhkan satu argumen")
		}
		f, ok := asFloat(a[0])
		if !ok {
			return nil, fmt.Errorf("argumen bukan angka")
		}
		return f, nil
	})
	reg([]string{"jadi_bulat"}, func(a []any) (any, error) {
		if len(a) != 1 {
			return nil, fmt.Errorf("jadi_bulat membutuhkan satu argumen")
		}
		f, ok := asFloat(a[0])
		if !ok {
			return nil, fmt.Errorf("argumen bukan angka")
		}
		return int64(f), nil
	})
	mathFns := map[string]func(float64) float64{"des_akar": math.Sqrt, "des_eksp": math.Exp, "des_ln": math.Log, "des_sin": math.Sin, "des_cos": math.Cos, "des_tanh": math.Tanh, "des_sigmoid": func(x float64) float64 { return 1 / (1 + math.Exp(-x)) }, "akar": math.Sqrt, "sin": math.Sin, "cos": math.Cos, "tan": math.Tan, "mutlak": math.Abs, "pembulatan": math.Round, "lantai": math.Floor, "langit": math.Ceil}
	for name, f := range mathFns {
		fn := f
		reg([]string{name, "standar.mengambang." + name}, func(a []any) (any, error) {
			if len(a) != 1 {
				return nil, fmt.Errorf("%s membutuhkan satu argumen", name)
			}
			x, ok := asFloat(a[0])
			if !ok {
				return nil, fmt.Errorf("argumen %s bukan angka", name)
			}
			return fn(x), nil
		})
	}
	reg([]string{"fpb", "standar.aritmetika.fpb"}, func(a []any) (any, error) {
		if len(a) != 2 {
			return nil, fmt.Errorf("fpb membutuhkan dua argumen")
		}
		x, _ := toInt(a[0])
		y, _ := toInt(a[1])
		x = absI(x)
		y = absI(y)
		for y != 0 {
			x, y = y, x%y
		}
		return x, nil
	})
	reg([]string{"kpk", "standar.aritmetika.kpk"}, func(a []any) (any, error) {
		if len(a) != 2 {
			return nil, fmt.Errorf("kpk membutuhkan dua argumen")
		}
		x, _ := toInt(a[0])
		y, _ := toInt(a[1])
		if x == 0 || y == 0 {
			return int64(0), nil
		}
		g := int64(1)
		xx, yy := absI(x), absI(y)
		for yy != 0 {
			g, yy = yy, xx%yy
			xx, g = g, xx%g
		}
		return absI(x*y) / xx, nil
	})
	reg([]string{"faktorial", "standar.aritmetika.faktorial"}, func(a []any) (any, error) {
		if len(a) != 1 {
			return nil, fmt.Errorf("faktorial membutuhkan satu argumen")
		}
		n, _ := toInt(a[0])
		if n < 0 || n > 20 {
			return nil, fmt.Errorf("faktorial hanya mendukung 0 sampai 20")
		}
		v := int64(1)
		for i := int64(2); i <= n; i++ {
			v *= i
		}
		return v, nil
	})
	reg([]string{"pangkat", "standar.aritmetika.pangkat"}, func(a []any) (any, error) {
		if len(a) != 2 {
			return nil, fmt.Errorf("pangkat membutuhkan dua argumen")
		}
		x, _ := toInt(a[0])
		n, _ := toInt(a[1])
		if n < 0 || n > 63 {
			return nil, fmt.Errorf("pangkat bulat membutuhkan eksponen 0 sampai 63")
		}
		v := int64(1)
		for i := int64(0); i < n; i++ {
			v *= x
		}
		return v, nil
	})
	reg([]string{"hash_djb2", "standar.hash.hash_djb2"}, func(a []any) (any, error) {
		if len(a) != 1 {
			return nil, fmt.Errorf("hash_djb2 membutuhkan satu argumen")
		}
		h := uint64(5381)
		for _, c := range []byte(display(a[0])) {
			h = ((h << 5) + h) + uint64(c)
		}
		return int64(h), nil
	})
	reg([]string{"hash_adler32", "standar.hash.hash_adler32"}, func(a []any) (any, error) {
		if len(a) != 1 {
			return nil, fmt.Errorf("hash_adler32 membutuhkan satu argumen")
		}
		var x, y uint32 = 1, 0
		for _, c := range []byte(display(a[0])) {
			x = (x + uint32(c)) % 65521
			y = (y + x) % 65521
		}
		return int64(y<<16 | x), nil
	})
	reg([]string{"desimal_akar"}, func(a []any) (any, error) {
		if len(a) != 1 {
			return nil, fmt.Errorf("desimal_akar membutuhkan satu argumen")
		}
		x, _ := asFloat(a[0])
		return math.Sqrt(x), nil
	})
	reg([]string{"sekarang", "standar.waktu.sekarang"}, func(a []any) (any, error) { return time.Now().Unix(), nil })
	reg([]string{"tunda", "standar.waktu.tunda"}, func(a []any) (any, error) {
		if len(a) != 1 {
			return nil, fmt.Errorf("tunda membutuhkan durasi milidetik")
		}
		n, _ := toInt(a[0])
		time.Sleep(time.Duration(n) * time.Millisecond)
		return int64(0), nil
	})
	reg([]string{"baca_teks", "standar.teks.baca_teks"}, func(a []any) (any, error) {
		line, e := r.stdin.ReadString('\n')
		if e != nil && len(line) == 0 {
			return "", nil
		}
		return strings.TrimRight(line, "\r\n"), nil
	})
	reg([]string{"baca_angka", "standar.layar.baca_angka"}, func(a []any) (any, error) {
		line, e := r.stdin.ReadString('\n')
		if e != nil && len(line) == 0 {
			return int64(0), nil
		}
		n, x := strconv.ParseInt(strings.TrimSpace(line), 10, 64)
		if x != nil {
			return int64(0), nil
		}
		return n, nil
	})
	reg([]string{"baca_baris", "standar.layar.baca_baris"}, func(a []any) (any, error) {
		if len(a) != 2 {
			return nil, fmt.Errorf("baca_baris membutuhkan larik tujuan dan batas byte")
		}
		dst, ok := a[0].([]any)
		if !ok {
			return nil, fmt.Errorf("wadah baca_baris harus berupa larik byte")
		}
		limit, e := toInt(a[1])
		if e != nil {
			return nil, e
		}
		if limit < 0 || limit > int64(len(dst)) {
			limit = int64(len(dst))
		}
		line, e := r.stdin.ReadString('\n')
		if e != nil && len(line) == 0 {
			return int64(-1), nil
		}
		raw := []byte(strings.TrimRight(line, "\r\n"))
		n := len(raw)
		if int64(n) >= limit && limit > 0 {
			n = int(limit - 1)
		}
		for i := 0; i < n; i++ {
			dst[i] = int64(raw[i])
		}
		if limit > 0 && n < len(dst) {
			dst[n] = int64(0)
		}
		return int64(n), nil
	})
	reg([]string{"baca_berkas", "standar.berkas.baca_berkas"}, func(a []any) (any, error) {
		if len(a) != 1 {
			return nil, fmt.Errorf("baca_berkas membutuhkan jalur")
		}
		b, e := os.ReadFile(display(a[0]))
		if e != nil {
			return nil, e
		}
		return string(b), nil
	})
	reg([]string{"tulis_berkas", "standar.berkas.tulis_berkas"}, func(a []any) (any, error) {
		if len(a) != 2 {
			return nil, fmt.Errorf("tulis_berkas membutuhkan jalur dan isi")
		}
		if e := os.WriteFile(display(a[0]), []byte(display(a[1])), 0644); e != nil {
			return nil, e
		}
		return int64(1), nil
	})
	reg([]string{"tambah_berkas", "standar.berkas.tambah_berkas"}, func(a []any) (any, error) {
		if len(a) != 2 {
			return nil, fmt.Errorf("tambah_berkas membutuhkan jalur dan isi")
		}
		f, e := os.OpenFile(display(a[0]), os.O_APPEND|os.O_CREATE|os.O_WRONLY, 0644)
		if e != nil {
			return nil, e
		}
		defer f.Close()
		_, e = f.WriteString(display(a[1]))
		if e != nil {
			return nil, e
		}
		return int64(1), nil
	})
	reg([]string{"ukuran_berkas", "standar.berkas.ukuran_berkas"}, func(a []any) (any, error) {
		if len(a) != 1 {
			return nil, fmt.Errorf("ukuran_berkas membutuhkan jalur")
		}
		s, e := os.Stat(display(a[0]))
		if e != nil {
			return int64(-1), nil
		}
		return s.Size(), nil
	})
	reg([]string{"hapus_berkas", "standar.berkas.hapus_berkas"}, func(a []any) (any, error) {
		if len(a) != 1 {
			return nil, fmt.Errorf("hapus_berkas membutuhkan jalur")
		}
		if e := os.Remove(display(a[0])); e != nil {
			return int64(0), nil
		}
		return int64(1), nil
	})
	reg([]string{"buat_direktori", "standar.direktori.buat_direktori"}, func(a []any) (any, error) {
		if len(a) != 1 {
			return nil, fmt.Errorf("buat_direktori membutuhkan jalur")
		}
		e := os.MkdirAll(display(a[0]), 0755)
		if e != nil {
			return int64(0), nil
		}
		return int64(1), nil
	})
	reg([]string{"hapus_direktori", "standar.direktori.hapus_direktori"}, func(a []any) (any, error) {
		if len(a) != 1 {
			return nil, fmt.Errorf("hapus_direktori membutuhkan jalur")
		}
		e := os.Remove(display(a[0]))
		if e != nil {
			return int64(0), nil
		}
		return int64(1), nil
	})
	reg([]string{"ubah_direktori", "standar.direktori.pindah_direktori"}, func(a []any) (any, error) {
		if len(a) != 1 {
			return nil, fmt.Errorf("ubah_direktori membutuhkan jalur")
		}
		e := os.Chdir(display(a[0]))
		if e != nil {
			return int64(0), nil
		}
		return int64(1), nil
	})
	reg([]string{"variabel_lingkungan", "standar.lingkungan.ambil"}, func(a []any) (any, error) {
		if len(a) != 1 {
			return nil, fmt.Errorf("variabel_lingkungan membutuhkan nama")
		}
		v := os.Getenv(display(a[0]))
		return v, nil
	})
	reg([]string{"atur_lingkungan", "standar.lingkungan.atur"}, func(a []any) (any, error) {
		if len(a) != 2 {
			return nil, fmt.Errorf("atur_lingkungan membutuhkan nama dan nilai")
		}
		if e := os.Setenv(display(a[0]), display(a[1])); e != nil {
			return int64(0), nil
		}
		return int64(1), nil
	})
	reg([]string{"argumen_jumlah", "standar.argumen.jumlah_argumen"}, func(a []any) (any, error) { return int64(len(os.Args)), nil })
	reg([]string{"argumen_ke", "standar.argumen.argumen_ke"}, func(a []any) (any, error) {
		if len(a) != 1 {
			return nil, fmt.Errorf("argumen_ke membutuhkan indeks")
		}
		i, _ := toInt(a[0])
		if i < 0 || i >= int64(len(os.Args)) {
			return "", nil
		}
		return os.Args[i], nil
	})
	reg([]string{"ubah_jalur", "standar.berkas.jalur_mutlak"}, func(a []any) (any, error) {
		if len(a) != 1 {
			return nil, fmt.Errorf("ubah_jalur membutuhkan jalur")
		}
		v, e := filepath.Abs(display(a[0]))
		return v, e
	})
	reg([]string{"sha256_teks"}, func(a []any) (any, error) {
		if len(a) != 1 {
			return nil, fmt.Errorf("sha256_teks membutuhkan teks")
		}
		h := sha256.Sum256([]byte(display(a[0])))
		return hex.EncodeToString(h[:]), nil
	})
	reg([]string{"hash_fnv"}, func(a []any) (any, error) {
		if len(a) != 1 {
			return nil, fmt.Errorf("hash_fnv membutuhkan teks")
		}
		h := fnv.New64a()
		_, _ = h.Write([]byte(display(a[0])))
		return int64(h.Sum64()), nil
	})
	reg([]string{"peta_baru", "standar.peta.peta_baru"}, func(a []any) (any, error) { return map[string]any{}, nil })
	reg([]string{"peta_isi", "standar.peta.peta_isi"}, func(a []any) (any, error) {
		if len(a) != 3 {
			return nil, fmt.Errorf("peta_isi membutuhkan peta, kunci, nilai")
		}
		m, ok := a[0].(map[string]any)
		if !ok {
			return nil, fmt.Errorf("argumen pertama bukan peta")
		}
		m[display(a[1])] = a[2]
		return int64(1), nil
	})
	reg([]string{"peta_ambil", "standar.peta.peta_ambil"}, func(a []any) (any, error) {
		if len(a) < 2 || len(a) > 3 {
			return nil, fmt.Errorf("peta_ambil membutuhkan peta, kunci, dan nilai baku opsional")
		}
		m, ok := a[0].(map[string]any)
		if !ok {
			return nil, fmt.Errorf("argumen pertama bukan peta")
		}
		v, ok := m[display(a[1])]
		if !ok {
			if len(a) == 3 {
				return a[2], nil
			}
			return int64(0), nil
		}
		return v, nil
	})
	reg([]string{"antrean_baru", "standar.antrean.antrean_baru"}, func(a []any) (any, error) { return map[string]any{"data": []any{}, "depan": int64(0)}, nil })
	reg([]string{"masuk_antrean", "standar.antrean.masuk_antrean"}, func(a []any) (any, error) {
		if len(a) != 2 {
			return nil, fmt.Errorf("masuk_antrean membutuhkan antrean dan nilai")
		}
		q, ok := a[0].(map[string]any)
		if !ok {
			return nil, fmt.Errorf("antrean tidak sah")
		}
		data, _ := q["data"].([]any)
		q["data"] = append(data, a[1])
		return int64(1), nil
	})
	reg([]string{"keluar_antrean", "standar.antrean.keluar_antrean"}, func(a []any) (any, error) {
		if len(a) != 1 {
			return nil, fmt.Errorf("keluar_antrean membutuhkan antrean")
		}
		q, ok := a[0].(map[string]any)
		if !ok {
			return nil, fmt.Errorf("antrean tidak sah")
		}
		data, _ := q["data"].([]any)
		front, _ := toInt(q["depan"])
		if front < 0 || front >= int64(len(data)) {
			return int64(0), nil
		}
		v := data[front]
		q["depan"] = front + 1
		if front > 64 && front*2 > int64(len(data)) {
			q["data"] = append([]any{}, data[front+1:]...)
			q["depan"] = int64(0)
		}
		return v, nil
	})
	reg([]string{"panjang_antrean", "standar.antrean.panjang_antrean"}, func(a []any) (any, error) {
		if len(a) != 1 {
			return nil, fmt.Errorf("panjang_antrean membutuhkan antrean")
		}
		q, ok := a[0].(map[string]any)
		if !ok {
			return nil, fmt.Errorf("antrean tidak sah")
		}
		d, _ := q["data"].([]any)
		f, _ := toInt(q["depan"])
		return int64(len(d)) - f, nil
	})
	reg([]string{"tumpukan_baru", "standar.tumpukan.tumpukan_baru"}, func(a []any) (any, error) { return map[string]any{"data": []any{}}, nil })
	reg([]string{"dorong", "standar.tumpukan.dorong"}, func(a []any) (any, error) {
		if len(a) != 2 {
			return nil, fmt.Errorf("dorong membutuhkan tumpukan dan nilai")
		}
		s, ok := a[0].(map[string]any)
		if !ok {
			return nil, fmt.Errorf("tumpukan tidak sah")
		}
		d, _ := s["data"].([]any)
		s["data"] = append(d, a[1])
		return int64(1), nil
	})
	reg([]string{"lihat_atas", "standar.tumpukan.lihat_atas"}, func(a []any) (any, error) {
		if len(a) != 1 {
			return nil, fmt.Errorf("lihat_atas membutuhkan tumpukan")
		}
		s, ok := a[0].(map[string]any)
		if !ok {
			return nil, fmt.Errorf("tumpukan tidak sah")
		}
		d, _ := s["data"].([]any)
		if len(d) == 0 {
			return int64(0), nil
		}
		return d[len(d)-1], nil
	})
	reg([]string{"ambil_atas", "standar.tumpukan.ambil_atas"}, func(a []any) (any, error) {
		if len(a) != 1 {
			return nil, fmt.Errorf("ambil_atas membutuhkan tumpukan")
		}
		s, ok := a[0].(map[string]any)
		if !ok {
			return nil, fmt.Errorf("tumpukan tidak sah")
		}
		d, _ := s["data"].([]any)
		if len(d) == 0 {
			return int64(0), nil
		}
		v := d[len(d)-1]
		s["data"] = d[:len(d)-1]
		return v, nil
	})
	reg([]string{"isi_tumpukan", "standar.tumpukan.isi_tumpukan"}, func(a []any) (any, error) {
		if len(a) != 1 {
			return nil, fmt.Errorf("isi_tumpukan membutuhkan tumpukan")
		}
		s, ok := a[0].(map[string]any)
		if !ok {
			return nil, fmt.Errorf("tumpukan tidak sah")
		}
		d, _ := s["data"].([]any)
		return int64(len(d)), nil
	})
	reg([]string{"peta_ada", "standar.peta.peta_ada"}, func(a []any) (any, error) {
		if len(a) != 2 {
			return nil, fmt.Errorf("peta_ada membutuhkan peta dan kunci")
		}
		m, ok := a[0].(map[string]any)
		if !ok {
			return nil, fmt.Errorf("peta tidak sah")
		}
		_, ok = m[display(a[1])]
		return boolInt(ok), nil
	})
	reg([]string{"peta_hapus", "standar.peta.peta_hapus"}, func(a []any) (any, error) {
		if len(a) != 2 {
			return nil, fmt.Errorf("peta_hapus membutuhkan peta dan kunci")
		}
		m, ok := a[0].(map[string]any)
		if !ok {
			return nil, fmt.Errorf("peta tidak sah")
		}
		if _, ok = m[display(a[1])]; !ok {
			return int64(0), nil
		}
		delete(m, display(a[1]))
		return int64(1), nil
	})
	reg([]string{"peta_banyak", "standar.peta.peta_banyak"}, func(a []any) (any, error) {
		if len(a) != 1 {
			return nil, fmt.Errorf("peta_banyak membutuhkan peta")
		}
		m, ok := a[0].(map[string]any)
		if !ok {
			return nil, fmt.Errorf("peta tidak sah")
		}
		return int64(len(m)), nil
	})
	reg([]string{"genap", "standar.bilangan.genap"}, func(a []any) (any, error) {
		if len(a) != 1 {
			return nil, fmt.Errorf("genap membutuhkan satu angka")
		}
		n, e := toInt(a[0])
		if e != nil {
			return nil, e
		}
		return boolInt(n%2 == 0), nil
	})
	reg([]string{"ganjil", "standar.bilangan.ganjil"}, func(a []any) (any, error) {
		if len(a) != 1 {
			return nil, fmt.Errorf("ganjil membutuhkan satu angka")
		}
		n, e := toInt(a[0])
		if e != nil {
			return nil, e
		}
		return boolInt(n%2 != 0), nil
	})
	reg([]string{"tanda_angka", "standar.bilangan.tanda_angka"}, func(a []any) (any, error) {
		if len(a) != 1 {
			return nil, fmt.Errorf("tanda_angka membutuhkan satu angka")
		}
		n, e := toInt(a[0])
		if e != nil {
			return nil, e
		}
		if n < 0 {
			return int64(-1), nil
		}
		if n > 0 {
			return int64(1), nil
		}
		return int64(0), nil
	})
	reg([]string{"habis_dibagi", "standar.bilangan.habis_dibagi"}, func(a []any) (any, error) {
		if len(a) != 2 {
			return nil, fmt.Errorf("habis_dibagi membutuhkan dua angka")
		}
		x, e := toInt(a[0])
		if e != nil {
			return nil, e
		}
		y, e := toInt(a[1])
		if e != nil {
			return nil, e
		}
		if y == 0 {
			return int64(0), nil
		}
		return boolInt(x%y == 0), nil
	})
	reg([]string{"geser_kiri", "standar.bit.geser_kiri"}, func(a []any) (any, error) {
		if len(a) != 2 {
			return nil, fmt.Errorf("geser_kiri membutuhkan dua angka")
		}
		x, _ := toInt(a[0])
		n, _ := toInt(a[1])
		return x << uint(n), nil
	})
	reg([]string{"geser_kanan", "standar.bit.geser_kanan"}, func(a []any) (any, error) {
		if len(a) != 2 {
			return nil, fmt.Errorf("geser_kanan membutuhkan dua angka")
		}
		x, _ := toInt(a[0])
		n, _ := toInt(a[1])
		return x >> uint(n), nil
	})
	reg([]string{"bit_ke", "standar.bit.bit_ke"}, func(a []any) (any, error) {
		if len(a) != 2 {
			return nil, fmt.Errorf("bit_ke membutuhkan angka dan indeks")
		}
		x, _ := toInt(a[0])
		n, _ := toInt(a[1])
		return (x >> uint(n)) & 1, nil
	})
	reg([]string{"bit_dan", "standar.bit.bit_dan"}, func(a []any) (any, error) {
		if len(a) != 2 {
			return nil, fmt.Errorf("bit_dan membutuhkan dua angka")
		}
		x, _ := toInt(a[0])
		y, _ := toInt(a[1])
		return x & y, nil
	})
	reg([]string{"bit_atau", "standar.bit.bit_atau"}, func(a []any) (any, error) {
		if len(a) != 2 {
			return nil, fmt.Errorf("bit_atau membutuhkan dua angka")
		}
		x, _ := toInt(a[0])
		y, _ := toInt(a[1])
		return x | y, nil
	})
	reg([]string{"bit_beda", "standar.bit.bit_beda"}, func(a []any) (any, error) {
		if len(a) != 2 {
			return nil, fmt.Errorf("bit_beda membutuhkan dua angka")
		}
		x, _ := toInt(a[0])
		y, _ := toInt(a[1])
		return x ^ y, nil
	})
	reg([]string{"hitung_bit_satu", "standar.bit.hitung_bit_satu"}, func(a []any) (any, error) {
		if len(a) != 1 {
			return nil, fmt.Errorf("hitung_bit_satu membutuhkan angka")
		}
		x, _ := toInt(a[0])
		n := 0
		for x != 0 {
			x &= x - 1
			n++
		}
		return int64(n), nil
	})
	reg([]string{"des_mutlak", "standar.mengambang.des_mutlak"}, func(a []any) (any, error) {
		if len(a) != 1 {
			return nil, fmt.Errorf("des_mutlak membutuhkan satu angka")
		}
		x, ok := asFloat(a[0])
		if !ok {
			return nil, fmt.Errorf("argumen bukan angka")
		}
		return math.Abs(x), nil
	})
	reg([]string{"sisa_bagi", "standar.aritmetika.sisa_bagi"}, func(a []any) (any, error) {
		if len(a) != 2 {
			return nil, fmt.Errorf("sisa_bagi membutuhkan dua angka")
		}
		x, e := toInt(a[0])
		if e != nil {
			return nil, e
		}
		y, e := toInt(a[1])
		if e != nil {
			return nil, e
		}
		if y == 0 {
			return nil, fmt.Errorf("sisa bagi dengan nol")
		}
		return x % y, nil
	})
	reg([]string{"isi_larik", "standar.larik.isi_larik"}, func(a []any) (any, error) {
		if len(a) != 3 {
			return nil, fmt.Errorf("isi_larik membutuhkan larik, indeks, dan nilai")
		}
		v, ok := a[0].([]any)
		if !ok {
			return nil, fmt.Errorf("argumen pertama bukan larik")
		}
		i, e := toInt(a[1])
		if e != nil {
			return nil, e
		}
		if i < 0 || i >= int64(len(v)) {
			return nil, fmt.Errorf("indeks larik di luar batas")
		}
		v[i] = a[2]
		return int64(1), nil
	})
	reg([]string{"salin_larik", "standar.larik.salin_larik"}, func(a []any) (any, error) {
		if len(a) != 1 {
			return nil, fmt.Errorf("salin_larik membutuhkan larik")
		}
		v, ok := a[0].([]any)
		if !ok {
			return nil, fmt.Errorf("argumen bukan larik")
		}
		out := append([]any{}, v...)
		return out, nil
	})
	reg([]string{"larik_sama", "standar.larik.larik_sama"}, func(a []any) (any, error) {
		if len(a) != 2 {
			return nil, fmt.Errorf("larik_sama membutuhkan dua larik")
		}
		return boolInt(equal(a[0], a[1])), nil
	})
	reg([]string{"tukar_larik", "standar.larik.tukar_larik"}, func(a []any) (any, error) {
		if len(a) != 3 {
			return nil, fmt.Errorf("tukar_larik membutuhkan larik dan dua indeks")
		}
		v, ok := a[0].([]any)
		if !ok {
			return nil, fmt.Errorf("argumen pertama bukan larik")
		}
		i, _ := toInt(a[1])
		j, _ := toInt(a[2])
		if i < 0 || j < 0 || i >= int64(len(v)) || j >= int64(len(v)) {
			return nil, fmt.Errorf("indeks larik di luar batas")
		}
		v[i], v[j] = v[j], v[i]
		return int64(1), nil
	})
	reg([]string{"jumlah_data", "standar.statistika.jumlah_data"}, func(a []any) (any, error) {
		v, e := dataSlice(a)
		if e != nil {
			return nil, e
		}
		sum := float64(0)
		for _, x := range v {
			n, ok := asFloat(x)
			if !ok {
				return nil, fmt.Errorf("data statistik harus berupa angka")
			}
			sum += n
		}
		return sum, nil
	})
	reg([]string{"rata_rata", "standar.statistika.rata_rata"}, func(a []any) (any, error) {
		v, e := dataSlice(a)
		if e != nil {
			return nil, e
		}
		if len(v) == 0 {
			return float64(0), nil
		}
		sum := float64(0)
		for _, x := range v {
			n, ok := asFloat(x)
			if !ok {
				return nil, fmt.Errorf("data statistik harus berupa angka")
			}
			sum += n
		}
		return sum / float64(len(v)), nil
	})
	reg([]string{"data_terkecil", "standar.statistika.data_terkecil"}, func(a []any) (any, error) {
		v, e := dataSlice(a)
		if e != nil {
			return nil, e
		}
		if len(v) == 0 {
			return int64(0), nil
		}
		best := v[0]
		for _, x := range v[1:] {
			if compare(x, best) < 0 {
				best = x
			}
		}
		return best, nil
	})
	reg([]string{"data_terbesar", "standar.statistika.data_terbesar"}, func(a []any) (any, error) {
		v, e := dataSlice(a)
		if e != nil {
			return nil, e
		}
		if len(v) == 0 {
			return int64(0), nil
		}
		best := v[0]
		for _, x := range v[1:] {
			if compare(x, best) > 0 {
				best = x
			}
		}
		return best, nil
	})
	reg([]string{"rata_kiri", "standar.formatteks.rata_kiri"}, func(a []any) (any, error) { return padText(a, false) })
	reg([]string{"rata_kanan", "standar.formatteks.rata_kanan"}, func(a []any) (any, error) { return padText(a, true) })
	reg([]string{"ulang_teks", "standar.formatteks.ulang_teks"}, func(a []any) (any, error) {
		if len(a) != 2 {
			return nil, fmt.Errorf("ulang_teks membutuhkan teks dan jumlah")
		}
		n, _ := toInt(a[1])
		if n < 0 || n > 100000 {
			return nil, fmt.Errorf("jumlah pengulangan di luar batas")
		}
		return strings.Repeat(display(a[0]), int(n)), nil
	})
	reg([]string{"ribuan", "standar.formatteks.ribuan"}, func(a []any) (any, error) {
		if len(a) != 1 {
			return nil, fmt.Errorf("ribuan membutuhkan angka")
		}
		n, _ := toInt(a[0])
		sign := ""
		if n < 0 {
			sign = "-"
			n = -n
		}
		s := strconv.FormatInt(n, 10)
		for i := len(s) - 3; i > 0; i -= 3 {
			s = s[:i] + "." + s[i:]
		}
		return sign + s, nil
	})
	reg([]string{"selesaikan_linear", "standar.aljabar.selesaikan_linear"}, func(a []any) (any, error) {
		if len(a) != 2 {
			return nil, fmt.Errorf("selesaikan_linear membutuhkan a dan b")
		}
		x, _ := asFloat(a[0])
		y, _ := asFloat(a[1])
		if x == 0 {
			return int64(0), nil
		}
		return -y / x, nil
	})
	reg([]string{"diskriminan", "standar.aljabar.diskriminan"}, func(a []any) (any, error) {
		if len(a) != 3 {
			return nil, fmt.Errorf("diskriminan membutuhkan a, b, c")
		}
		x, _ := asFloat(a[0])
		y, _ := asFloat(a[1])
		z, _ := asFloat(a[2])
		return y*y - 4*x*z, nil
	})
	reg([]string{"nilai_polinom", "standar.aljabar.nilai_polinom"}, func(a []any) (any, error) {
		if len(a) != 3 {
			return nil, fmt.Errorf("nilai_polinom membutuhkan koefisien, banyak, dan x")
		}
		v, ok := a[0].([]any)
		if !ok {
			return nil, fmt.Errorf("koefisien harus larik")
		}
		n, _ := toInt(a[1])
		x, _ := asFloat(a[2])
		if n > int64(len(v)) {
			n = int64(len(v))
		}
		out := float64(0)
		for i := int64(0); i < n; i++ {
			c, _ := asFloat(v[i])
			out = out*x + c
		}
		return out, nil
	})
	reg([]string{"luas_persegi_panjang", "standar.geometri.luas_persegi_panjang"}, func(a []any) (any, error) {
		if len(a) != 2 {
			return nil, fmt.Errorf("luas_persegi_panjang membutuhkan dua angka")
		}
		x, _ := asFloat(a[0])
		y, _ := asFloat(a[1])
		return x * y, nil
	})
	reg([]string{"keliling_persegi_panjang", "standar.geometri.keliling_persegi_panjang"}, func(a []any) (any, error) {
		if len(a) != 2 {
			return nil, fmt.Errorf("keliling_persegi_panjang membutuhkan dua angka")
		}
		x, _ := asFloat(a[0])
		y, _ := asFloat(a[1])
		return 2 * (x + y), nil
	})
	reg([]string{"luas_segitiga", "standar.geometri.luas_segitiga"}, func(a []any) (any, error) {
		if len(a) != 2 {
			return nil, fmt.Errorf("luas_segitiga membutuhkan alas dan tinggi")
		}
		x, _ := asFloat(a[0])
		y, _ := asFloat(a[1])
		return x * y / 2, nil
	})
	reg([]string{"luas_lingkaran", "standar.geometri.luas_lingkaran"}, func(a []any) (any, error) {
		if len(a) != 1 {
			return nil, fmt.Errorf("luas_lingkaran membutuhkan jari-jari")
		}
		x, _ := asFloat(a[0])
		return (355.0 / 113.0) * x * x, nil
	})
	reg([]string{"keliling_lingkaran", "standar.geometri.keliling_lingkaran"}, func(a []any) (any, error) {
		if len(a) != 1 {
			return nil, fmt.Errorf("keliling_lingkaran membutuhkan jari-jari")
		}
		x, _ := asFloat(a[0])
		return 2 * (355.0 / 113.0) * x, nil
	})
	reg([]string{"jarak_kuadrat", "standar.geometri.jarak_kuadrat"}, func(a []any) (any, error) {
		if len(a) != 4 {
			return nil, fmt.Errorf("jarak_kuadrat membutuhkan x1,y1,x2,y2")
		}
		x1, _ := asFloat(a[0])
		y1, _ := asFloat(a[1])
		x2, _ := asFloat(a[2])
		y2, _ := asFloat(a[3])
		dx := x2 - x1
		dy := y2 - y1
		return dx*dx + dy*dy, nil
	})
	reg([]string{"cocok_pola", "standar.pola.cocok_pola"}, func(a []any) (any, error) {
		if len(a) != 2 {
			return nil, fmt.Errorf("cocok_pola membutuhkan teks dan pola")
		}
		ok, e := filepath.Match(display(a[1]), display(a[0]))
		if e != nil {
			return nil, e
		}
		return boolInt(ok), nil
	})
	reg([]string{"ada_lingkungan", "standar.lingkungan.ada_lingkungan"}, func(a []any) (any, error) {
		if len(a) != 1 {
			return nil, fmt.Errorf("ada_lingkungan membutuhkan nama")
		}
		_, ok := os.LookupEnv(display(a[0]))
		return boolInt(ok), nil
	})
	reg([]string{"baca_lingkungan", "standar.lingkungan.baca_lingkungan"}, func(a []any) (any, error) {
		if len(a) != 1 {
			return nil, fmt.Errorf("baca_lingkungan membutuhkan nama")
		}
		return os.Getenv(display(a[0])), nil
	})
	reg([]string{"detik_sekarang", "standar.waktu.detik_sekarang"}, func(a []any) (any, error) { return time.Now().Unix(), nil })
	reg([]string{"jam_sekarang", "standar.waktu.jam_sekarang"}, func(a []any) (any, error) { return int64(time.Now().Hour()), nil })
	reg([]string{"menit_sekarang", "standar.waktu.menit_sekarang"}, func(a []any) (any, error) { return int64(time.Now().Minute()), nil })
	reg([]string{"tidur_milidetik", "standar.waktu.tidur_milidetik"}, func(a []any) (any, error) {
		if len(a) != 1 {
			return nil, fmt.Errorf("tidur_milidetik membutuhkan durasi")
		}
		n, e := toInt(a[0])
		if e != nil {
			return nil, e
		}
		if n < 0 || n > 86_400_000 {
			return nil, fmt.Errorf("durasi tidur di luar batas")
		}
		time.Sleep(time.Duration(n) * time.Millisecond)
		return int64(0), nil
	})
	reg([]string{"terbilang", "standar.bahasa.terbilang"}, func(a []any) (any, error) {
		if len(a) != 1 {
			return nil, fmt.Errorf("terbilang membutuhkan angka")
		}
		n, e := toInt(a[0])
		if e != nil {
			return nil, e
		}
		return terbilangID(n), nil
	})
	reg([]string{"sapaan", "standar.bahasa.sapaan"}, func(a []any) (any, error) {
		if len(a) != 1 {
			return nil, fmt.Errorf("sapaan membutuhkan jam")
		}
		h, _ := toInt(a[0])
		if h < 0 || h > 23 {
			return "Halo", nil
		}
		if h < 11 {
			return "Selamat pagi", nil
		}
		if h < 15 {
			return "Selamat siang", nil
		}
		if h < 18 {
			return "Selamat sore", nil
		}
		return "Selamat malam", nil
	})
}
