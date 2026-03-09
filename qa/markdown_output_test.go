// Package qa contains markdown output verification tests (T-76).
// Note: morex is a TUI application that writes to the terminal buffer via
// crossterm alternate screen, not to stdout. In non-TTY environments (CI),
// stdout is always empty, so only no-panic assertions are possible here.
// Content correctness is validated by Rust unit tests in src/markdown.rs.
package qa

import (
	"testing"

	"github.com/serkanb/morex/qa/harness"
)

// T-76: Markdown output verification

// TestMarkdownHeadingNoPanic verifies that a markdown h1 heading does not crash.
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
