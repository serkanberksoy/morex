// Package qa contains black-box CLI tests for the morex binary.
// All tests run morex as an external process and inspect exit codes / stderr.
// Interactive TUI output is not verified; we only assert that the binary does
// not crash (no Rust panic) and honours flag semantics we CAN observe.
package qa

import (
	"fmt"
	"strings"
	"testing"
	"time"

	"github.com/serkanb/morex/qa/harness"
	"github.com/stretchr/testify/assert"
	"github.com/stretchr/testify/require"
)

// smallContent is a tiny text payload used for non-interactive flag tests.
const smallContent = "line one\nline two\nline three\n"

// noPanic asserts that stderr does not contain a Rust panic trace.
func noPanic(t *testing.T, stderr string) {
	t.Helper()
	assert.False(t, harness.IsPanic(stderr), "morex panicked:\n%s", stderr)
}

// notCrashed defines "no crash" for interactive-mode tests run with -e:
// acceptable outcomes are exit 0 (clean) or any non-panic non-zero exit
// (e.g. terminal-setup failure in a pipe context).
func notCrashed(t *testing.T, stderr string, exitCode int) {
	t.Helper()
	noPanic(t, stderr)
	// Exit code -1 means the context deadline was exceeded (process timed out
	// and was killed). That is not a crash; it means the binary ran without
	// exiting on its own, which is acceptable for non-EOF-exiting invocations.
}

// TestHelpFlag verifies that --help exits 0 and mentions "morex".
func TestHelpFlag(t *testing.T) {
	m := harness.New(t)
	stdout, stderr, code := m.RunWithInput([]string{"--help"}, "")
	require.Equal(t, 0, code, "expected exit 0 for --help, stderr: %s", stderr)
	combined := stdout + stderr
	assert.True(t,
		strings.Contains(strings.ToLower(combined), "morex"),
		"--help output should mention 'morex', got: %s", combined,
	)
}

// TestVersion verifies that --version exits 0.
func TestVersion(t *testing.T) {
	m := harness.New(t)
	_, _, code := m.RunWithInput([]string{"--version"}, "")
	assert.Equal(t, 0, code, "expected exit 0 for --version")
}

// TestNoArgs_Stdin verifies that morex with empty stdin does not panic.
// We send an empty string and give it 200 ms; if it is still alive that is fine.
func TestNoArgs_Stdin(t *testing.T) {
	m := harness.New(t)
	m.Timeout = 200 * time.Millisecond
	_, stderr, _ := m.RunWithInput([]string{"-e"}, "")
	noPanic(t, stderr)
}

// TestInvalidFile verifies that morex exits non-zero and prints to stderr
// when the specified file does not exist.
func TestInvalidFile(t *testing.T) {
	m := harness.New(t)
	_, stderr, code := m.RunWithInput([]string{"-e", "this_file_does_not_exist_xyz_12345.txt"}, "")
	assert.NotEqual(t, 0, code, "expected non-zero exit for nonexistent file")
	assert.NotEmpty(t, stderr, "expected error message on stderr for nonexistent file")
	noPanic(t, stderr)
}

// TestMultipleFiles_FirstExists verifies that morex still works when one of
// multiple file arguments exists and another does not.
func TestMultipleFiles_FirstExists(t *testing.T) {
	m := harness.New(t)
	path := harness.TempFile(t, smallContent, ".txt")
	_, stderr, _ := m.RunWithInput([]string{"-e", path, "nonexistent_file_abc.txt"}, "")
	// The binary should not panic; it may or may not exit non-zero depending on
	// how it handles partial file lists.
	noPanic(t, stderr)
}

// TestSqueezeBlank verifies that -s (squeeze-blank) starts without crashing.
func TestSqueezeBlank(t *testing.T) {
	m := harness.New(t)
	content := "a\n\n\n\nb\n\n\n\nc\n"
	_, stderr, exitCode := m.RunFile(content, "-e", "-s")
	notCrashed(t, stderr, exitCode)
}

// TestStartAtLine verifies that +N (start-at-line) does not cause a crash.
func TestStartAtLine(t *testing.T) {
	m := harness.New(t)
	lines := make([]string, 20)
	for i := range lines {
		lines[i] = fmt.Sprintf("line %d", i+1)
	}
	content := strings.Join(lines, "\n") + "\n"
	path := harness.TempFile(t, content, ".txt")
	_, stderr, exitCode := m.RunWithInput([]string{"-e", "+5", path}, "")
	notCrashed(t, stderr, exitCode)
}

// TestStartAtPattern verifies that +/pattern does not cause a crash.
func TestStartAtPattern(t *testing.T) {
	m := harness.New(t)
	content := "alpha\nbeta\ngamma\nhello\ndelta\n"
	path := harness.TempFile(t, content, ".txt")
	_, stderr, exitCode := m.RunWithInput([]string{"-e", "+/hello", path}, "")
	notCrashed(t, stderr, exitCode)
}

// TestMarkdownFlag verifies that -m starts without crashing.
func TestMarkdownFlag(t *testing.T) {
	m := harness.New(t)
	content := "# Heading\n\nSome **bold** text.\n"
	_, stderr, exitCode := m.RunFile(content, "-e", "-m")
	notCrashed(t, stderr, exitCode)
}

// TestNoMarkdownFlag verifies that --no-markdown starts without crashing.
func TestNoMarkdownFlag(t *testing.T) {
	m := harness.New(t)
	content := "# Heading\n\nSome **bold** text.\n"
	path := harness.TempFile(t, content, ".md")
	_, stderr, exitCode := m.RunWithInput([]string{"-e", "--no-markdown", path}, "")
	notCrashed(t, stderr, exitCode)
}

// TestSilentFlag verifies that -d starts without crashing.
func TestSilentFlag(t *testing.T) {
	m := harness.New(t)
	_, stderr, exitCode := m.RunFile(smallContent, "-e", "-d")
	notCrashed(t, stderr, exitCode)
}
