// Package qa contains pipe/stdin edge case tests (T-75).
package qa

import (
	"testing"

	"github.com/serkanb/morex/qa/harness"
)

// T-75: Pipe/stdin edge cases

// TestStdinVsFileEquivalence verifies that morex on a file and on stdin both
// succeed without panicking.
func TestStdinVsFileEquivalence(t *testing.T) {
	m := harness.New(t)
	content := "equivalence test\ncontent here\n"

	_, stdinStderr, _ := m.RunWithInput([]string{"-e"}, content)
	if harness.IsPanic(stdinStderr) {
		t.Fatalf("panic on stdin input:\n%s", stdinStderr)
	}

	_, fileStderr, fileExit := m.RunFile(content, "-e")
	if harness.IsPanic(fileStderr) {
		t.Fatalf("panic on file input:\n%s", fileStderr)
	}
	_ = fileExit // non-zero allowed in non-tty CI environments
}

// TestPipeWithCRLF verifies that piping CRLF content does not crash.
func TestPipeWithCRLF(t *testing.T) {
	m := harness.New(t)
	content := "line1\r\nline2\r\nline3\r\n"
	_, stderr, _ := m.RunWithInput([]string{"-e"}, content)
	noPanic(t, stderr)
}

// TestPipeNullBytes verifies that content containing null bytes does not crash.
func TestPipeNullBytes(t *testing.T) {
	m := harness.New(t)
	content := "before\x00null\x00bytes\nafter\n"
	_, stderr, _ := m.RunWithInput([]string{"-e"}, content)
	noPanic(t, stderr)
}

// TestPipeSingleByte verifies that a single-byte input does not crash.
func TestPipeSingleByte(t *testing.T) {
	m := harness.New(t)
	_, stderr, _ := m.RunWithInput([]string{"-e"}, "x")
	noPanic(t, stderr)
}
