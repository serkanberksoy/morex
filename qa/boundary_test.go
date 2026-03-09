// Package qa contains boundary tests for start-at-line behaviour (T-70).
package qa

import (
	"testing"

	"github.com/serkanb/morex/qa/harness"
)

// T-70: Start-at-line boundary tests

// TestStartAtLineZero verifies that +0 starts at the beginning without crashing.
func TestStartAtLineZero(t *testing.T) {
	m := harness.New(t)
	content := generateLines(20)
	_, stderr, exitCode := m.RunFile(content, "+0", "-e")
	notCrashed(t, stderr, exitCode)
}

// TestStartAtLineOutOfBounds verifies that +999999 on a small file clamps to end,
// not crash.
func TestStartAtLineOutOfBounds(t *testing.T) {
	m := harness.New(t)
	content := generateLines(10)
	_, stderr, _ := m.RunFile(content, "+999999", "-e")
	noPanic(t, stderr)
}

// TestStartAtLineInvalidFormat verifies that +notanumber does not crash.
func TestStartAtLineInvalidFormat(t *testing.T) {
	m := harness.New(t)
	content := generateLines(10)
	_, stderr, _ := m.RunFile(content, "+notanumber", "-e")
	noPanic(t, stderr)
}
