package runtime

import (
	"math"
	"testing"
)

func TestPotongBuiltinByteSemanticsWithoutOverflow(t *testing.T) {
	r := New()
	potong := r.builtins["potong"]

	tests := []struct {
		name  string
		text  string
		start int64
		count int64
		want  string
	}{
		{"ordinary", "abcdef", 1, 3, "bcd"},
		{"negative start", "abcdef", -4, 2, "ab"},
		{"start beyond end", "abcdef", 99, 3, ""},
		{"negative length", "abcdef", 2, -1, ""},
		{"long length clamps", "abcdef", 2, 99, "cdef"},
		{"utf8 byte semantics", "A€B", 1, 1, string([]byte{0xE2})},
		{"large length does not overflow", "abcdef", 1, math.MaxInt64, "bcdef"},
		{"empty", "", 0, 1, ""},
	}

	for _, tc := range tests {
		t.Run(tc.name, func(t *testing.T) {
			got, err := potong([]any{tc.text, tc.start, tc.count})
			if err != nil {
				t.Fatalf("potong returned error: %v", err)
			}
			if got != tc.want {
				t.Fatalf("potong(%q, %d, %d) = %q, want %q", tc.text, tc.start, tc.count, got, tc.want)
			}
		})
	}
}
