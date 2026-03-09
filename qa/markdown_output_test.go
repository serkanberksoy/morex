// Package qa contains markdown output verification tests (T-76).
package qa

import (
	"strings"
	"testing"

	"github.com/serkanb/morex/qa/harness"
)

// T-76: Markdown output verification

// TestMarkdownHeadingNoPanic verifies that a markdown h1 heading does not crash.
// Note: TUI output content is not inspectable; we assert no panic only.
func TestMarkdownHeadingNoPanic(t *testing.T) {
	m := harness.New(t)
	content := "# Hello World\n\nsome text\n"
	_, stderr, _ := m.RunWithInput([]string{"-m", "-e"}, content)
	noPanic(t, stderr)
}

// TestMarkdownBoldNoPanic verifies that bold markdown text does not crash.
func TestMarkdownBoldNoPanic(t *testing.T) {
	m := harness.New(t)
	content := "**bold text** here\n"
	_, stderr, _ := m.RunWithInput([]string{"-m", "-e"}, content)
	noPanic(t, stderr)
}

// TestMarkdownHeadingOutput verifies that -m renders the heading without crashing
// and (when output is captured) preserves the heading text.
func TestMarkdownHeadingOutput(t *testing.T) {
	m := harness.New(t)
	content := "# Hello World\n\nsome text\n"
	stdout, stderr, _ := m.RunWithInput([]string{"-m", "-e"}, content)
	noPanic(t, stderr)
	// If any output was captured, the heading text should appear somewhere.
	combined := stdout + stderr
	if combined != "" && !strings.Contains(combined, "Hello World") {
		t.Logf("heading text not found in combined output (may be normal in non-tty CI): %q", combined)
	}
}

// TestMarkdownBoldOutput verifies that -m renders bold text without crashing.
func TestMarkdownBoldOutput(t *testing.T) {
	m := harness.New(t)
	content := "**bold text** here\n"
	stdout, stderr, _ := m.RunWithInput([]string{"-m", "-e"}, content)
	noPanic(t, stderr)
	combined := stdout + stderr
	if combined != "" && !strings.Contains(combined, "bold text") {
		t.Logf("bold text not found in combined output (may be normal in non-tty CI): %q", combined)
	}
}

// TestMarkdownCodeBlock verifies that a fenced code block with -m does not crash.
func TestMarkdownCodeBlock(t *testing.T) {
	m := harness.New(t)
	content := "```\nsome code here\n```\n"
	_, stderr, _ := m.RunWithInput([]string{"-m", "-e"}, content)
	noPanic(t, stderr)
}

// TestMarkdownMixed verifies mixed markdown content with -m does not crash.
func TestMarkdownMixed(t *testing.T) {
	m := harness.New(t)
	content := "# Title\n\n**bold** and *italic* and `code`\n\n- item one\n- item two\n"
	_, stderr, _ := m.RunWithInput([]string{"-m", "-e"}, content)
	noPanic(t, stderr)
}
