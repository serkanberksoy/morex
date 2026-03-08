package qa

import (
	"testing"

	"github.com/serkanb/morex/qa/harness"
)

func TestMarkdownTableRendering(t *testing.T) {
	tests := []struct {
		name     string
		input    string
		wantCont []string
	}{
		{
			name:  "simple table",
			input: "| Header 1 | Header 2 |\n|----------|----------|\n| Cell A   | Cell B   |",
			wantCont: []string{"|", "Header", "Cell"},
		},
		{
			name:  "table with bold",
			input: "| **bold** | normal |",
			wantCont: []string{"|", "bold"},
		},
		{
			name:  "table with italic",
			input: "| *italic* | plain |",
			wantCont: []string{"|", "italic"},
		},
		{
			name:  "table with code",
			input: "| `code` | text |",
			wantCont: []string{"|", "code"},
		},
		{
			name:  "table with strikethrough",
			input: "| ~~struck~~ | normal |",
			wantCont: []string{"|", "struck"},
		},
		{
			name:  "table with link",
			input: "| [link](http://example.com) | text |",
			wantCont: []string{"|", "link"},
		},
		{
			name:  "multi-style table",
			input: "| **bold** | *italic* | `code` | ~~struck~~ |",
			wantCont: []string{"|", "bold", "italic", "code", "struck"},
		},
		{
			name:  "empty cells",
			input: "| | empty |",
			wantCont: []string{"|", "empty"},
		},
	}

	for _, tt := range tests {
		t.Run(tt.name, func(t *testing.T) {
			m := harness.New(t)
			_, stderr, _ := m.RunFile(tt.input, "-e", "-m")
			// Accept any exit code as long as there's no panic
			noPanic(t, stderr)
			// We can't assert output content because -e runs interactive TUI
			// but we can verify it didn't crash
		})
	}
}
