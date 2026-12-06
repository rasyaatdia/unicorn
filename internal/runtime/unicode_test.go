package runtime

import (
	"testing"
)

func TestUnicodeBuiltins(t *testing.T) {
	r := New()
	decode := r.builtins["huruf_dari_kode"]
	encode := r.builtins["kode_huruf"]

	cases := []struct {
		code int64
		want string
	}{
		{0, "\x00"},
		{8, "\b"},
		{12, "\f"},
		{65, "A"},
		{8364, "€"},
		{128512, "😀"},
	}
	for _, tc := range cases {
		got, err := decode([]any{tc.code})
		if err != nil {
			t.Fatalf("huruf_dari_kode(%d): %v", tc.code, err)
		}
		if got != tc.want {
			t.Errorf("huruf_dari_kode(%d) = %q, want %q", tc.code, got, tc.want)
		}
	}

	for _, code := range []int64{-1, 0xD800, 0xDFFF, 0x110000} {
		if _, err := decode([]any{code}); err == nil {
			t.Errorf("huruf_dari_kode(%d) should reject invalid scalar", code)
		}
	}

	for _, tc := range []struct {
		text string
		want int64
	}{
		{"A", 65},
		{"€", 8364},
		{"😀", 128512},
		{"", -1},
		{"ab", -1},
		{"\xF0", -1},
	} {
		got, err := encode([]any{tc.text})
		if err != nil {
			t.Fatalf("kode_huruf(%q): %v", tc.text, err)
		}
		if got != tc.want {
			t.Errorf("kode_huruf(%q) = %v, want %d", tc.text, got, tc.want)
		}
	}
}
