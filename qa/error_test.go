package qa

import (
	"strconv"
	"strings"
	"testing"

	"github.com/serkanb/morex/qa/harness"
)

func TestErrorHandling(t *testing.T) {
	tests := []struct {
		name      string
		args      []string
		input     string
		wantPanic bool
	}{
		{
			name:  "empty input",
			args:  []string{"-e"},
			input: "",
		},
		{
			name:  "large input",
			args:  []string{"-e"},
			input: generateLinesErrorTest(10000),
		},
		{
			name:  "invalid regex pattern",
			args:  []string{"-e", "+/[invalid[regex"},
			input: "normal text",
		},
		{
			name:  "very long line",
			args:  []string{"-e"},
			input: "x" + strings.Repeat("a", 5000),
		},
		{
			name:  "binary data",
			args:  []string{"-e"},
			input: string([]byte{0, 1, 2, 3, 4, 255, 254, 253}),
		},
	}

	for _, tt := range tests {
		t.Run(tt.name, func(t *testing.T) {
			m := harness.New(t)
			_, stderr, _ := m.RunWithInput(tt.args, tt.input)
			noPanic(t, stderr)
			// Accept any exit code as long as there's no panic
		})
	}
}

func generateLinesErrorTest(n int) string {
	var sb strings.Builder
	sb.Grow(n * 50)
	for i := 1; i <= n; i++ {
		sb.WriteString("line ")
		sb.WriteString(strconv.Itoa(i))
		sb.WriteString(": the quick brown fox jumps over the lazy dog\\n")
	}
	return sb.String()
}
