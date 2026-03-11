package qa

import (
	"strings"
	"testing"

	"github.com/serkanb/morex/qa/harness"
)

// TestTaskListNoPanic verifies - [ ] / - [x] task lists don't crash morex
func TestTaskListNoPanic(t *testing.T) {
	m := harness.New(t)
	content := "- [ ] unchecked\n- [x] checked\n"
	_, stderr, _ := m.RunFile(content, "-e", "-m")
	noPanic(t, stderr)
}

// TestNestedListNoPanic verifies nested lists don't crash
func TestNestedListNoPanic(t *testing.T) {
	m := harness.New(t)
	content := "- outer\n  - inner\n    - deep\n"
	_, stderr, _ := m.RunFile(content, "-e", "-m")
	noPanic(t, stderr)
}

// TestTableAlignmentNoPanic verifies table with header separator doesn't crash
func TestTableAlignmentNoPanic(t *testing.T) {
	m := harness.New(t)
	content := "| Header A | Header B |\n|---|---|\n| short | a very long value |\n"
	_, stderr, _ := m.RunFile(content, "-e", "-m")
	noPanic(t, stderr)
}

// TestH5H6NoPanic verifies H5/H6 headings don't crash
func TestH5H6NoPanic(t *testing.T) {
	m := harness.New(t)
	content := "##### H5 heading\n###### H6 heading\n"
	_, stderr, _ := m.RunFile(content, "-e", "-m")
	noPanic(t, stderr)
}

// TestLongParagraphWrapNoPanic verifies long paragraphs wrap without crash
func TestLongParagraphWrapNoPanic(t *testing.T) {
	m := harness.New(t)
	// 20 words that will definitely exceed 80 chars
	words := strings.Repeat("longword ", 20)
	_, stderr, _ := m.RunFile(words+"\n", "-e", "-m")
	noPanic(t, stderr)
}
