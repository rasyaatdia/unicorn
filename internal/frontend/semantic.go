package frontend

import "fmt"

func Analyze(p *Program) error {
	functions := map[string][]string{}
	prototypes := map[string][]string{}
	for _, s := range p.Body {
		if s.Kind == "function" {
			if _, ok := functions[s.Name]; ok {
				return fmt.Errorf("baris %d: fungsi %s didefinisikan lebih dari sekali", s.Line, s.Name)
			}
			functions[s.Name] = s.Params
		}
		if s.Kind == "prototype" {
			prototypes[s.Name] = s.Params
		}
	}
	for name, params := range prototypes {
		got, ok := functions[name]
		if !ok {
			return fmt.Errorf("deklarasi bakal %s tidak memiliki definisi fungsi", name)
		}
		if len(got) != len(params) {
			return fmt.Errorf("jumlah parameter deklarasi bakal %s tidak cocok", name)
		}
	}
	for _, s := range p.Body {
		if err := analyzeStmt(s, 0, 0, false); err != nil {
			return err
		}
	}
	return nil
}

func analyzeStmt(s *Stmt, loops, funcs int, inFunction bool) error {
	if s == nil {
		return nil
	}
	switch s.Kind {
	case "break", "continue":
		if loops == 0 {
			return fmt.Errorf("baris %d: %s hanya boleh dipakai di dalam perulangan", s.Line, map[string]string{"break": "berhenti", "continue": "lanjut"}[s.Kind])
		}
	case "return":
		if !inFunction {
			return fmt.Errorf("baris %d: kembalikan hanya boleh dipakai di dalam fungsi", s.Line)
		}
	case "function":
		if funcs > 0 {
			return fmt.Errorf("baris %d: fungsi tidak boleh dideklarasikan di dalam blok lain", s.Line)
		}
		for _, child := range s.Body {
			if err := analyzeStmt(child, 0, funcs+1, true); err != nil {
				return err
			}
		}
		return nil
	case "while", "range":
		for _, child := range s.Body {
			if err := analyzeStmt(child, loops+1, funcs, inFunction); err != nil {
				return err
			}
		}
		return nil
	case "if":
		for _, child := range s.Body {
			if err := analyzeStmt(child, loops, funcs, inFunction); err != nil {
				return err
			}
		}
		for _, child := range s.Else {
			if err := analyzeStmt(child, loops, funcs, inFunction); err != nil {
				return err
			}
		}
		return nil
	case "switch":
		for _, c := range s.Cases {
			for _, child := range c.Body {
				if err := analyzeStmt(child, loops, funcs, inFunction); err != nil {
					return err
				}
			}
		}
		return nil
	case "try":
		for _, child := range s.Body {
			if err := analyzeStmt(child, loops, funcs, inFunction); err != nil {
				return err
			}
		}
		for _, child := range s.Else {
			if err := analyzeStmt(child, loops, funcs, inFunction); err != nil {
				return err
			}
		}
		return nil
	}
	return nil
}
