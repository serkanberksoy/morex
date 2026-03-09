// Package qa contains tests for untested CLI flags (T-74).
package qa

import (
	"testing"

	"github.com/serkanb/morex/qa/harness"
)

// T-74: Untested CLI flags

// TestFlagNoPause verifies that -f (follow/no-pause) flag does not crash.
func TestFlagNoPause(t *testing.T) {
	m := harness.New(t)
	_, stderr, _ := m.RunFile(generateLines(5), "-f", "-e")
	noPanic(t, stderr)
}

// TestFlagCleanPrint verifies that -c (clean print) flag does not crash.
func TestFlagCleanPrint(t *testing.T) {
	m := harness.New(t)
	_, stderr, _ := m.RunFile(generateLines(5), "-c", "-e")
	noPanic(t, stderr)
}

// TestFlagLinesPerScreen verifies that -n 5 sets 5 lines per screen without crashing.
func TestFlagLinesPerScreen(t *testing.T) {
	m := harness.New(t)
	_, stderr, _ := m.RunFile(generateLines(20), "-n", "5", "-e")
	noPanic(t, stderr)
}

// TestFlagLinesPerScreenZero verifies that -n 0 does not crash.
func TestFlagLinesPerScreenZero(t *testing.T) {
	m := harness.New(t)
	_, stderr, _ := m.RunFile(generateLines(10), "-n", "0", "-e")
	noPanic(t, stderr)
}
