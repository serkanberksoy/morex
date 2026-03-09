// Package qa contains error condition tests (T-72) and edge case tests (T-77).
package qa

import (
	"os"
	"os/exec"
	"strings"
	"testing"

	"github.com/serkanb/morex/qa/harness"
)

// T-72: Error condition tests

// TestDirectoryAsFile verifies that passing a directory instead of a file does
// not panic (it may exit non-zero, but must not Rust-panic).
func TestDirectoryAsFile(t *testing.T) {
	bin, err := harness.ResolveBinaryPath()
	if err != nil {
		t.Skipf("morex binary not found: %v", err)
	}

	dir, err := os.MkdirTemp("", "morex-dir-test-*")
	if err != nil {
		t.Fatalf("could not create temp dir: %v", err)
	}
	defer os.RemoveAll(dir)

	out, err := exec.Command(bin, dir, "-e").CombinedOutput()
	_ = err // non-zero exit is acceptable
	stderr := string(out)
	if harness.IsPanic(stderr) {
		t.Fatalf("panic on directory input:\n%s", stderr)
	}
}

// TestEmptyFileWithMarkdown verifies that an empty file rendered with -m does
// not crash.
func TestEmptyFileWithMarkdown(t *testing.T) {
	m := harness.New(t)
	_, stderr, _ := m.RunFile("", "-m", "-e")
	noPanic(t, stderr)
}

// TestUnicodeContent verifies that multi-byte Unicode content does not crash.
func TestUnicodeContent(t *testing.T) {
	m := harness.New(t)
	content := "Hello 世界\nCafé au lait\nRésumé\n"
	_, stderr, exitCode := m.RunWithInput([]string{"-e"}, content)
	notCrashed(t, stderr, exitCode)
}

// TestCRLFLineEndings verifies that Windows-style CRLF line endings do not crash.
func TestCRLFLineEndings(t *testing.T) {
	m := harness.New(t)
	content := "line one\r\nline two\r\nline three\r\n"
	_, stderr, _ := m.RunWithInput([]string{"-e"}, content)
	noPanic(t, stderr)
}

// T-77: Edge cases

// TestScrollPastEOF verifies that a file shorter than the viewport does not crash.
func TestScrollPastEOF(t *testing.T) {
	m := harness.New(t)
	_, stderr, _ := m.RunFile("line1\nline2\nline3\n", "-e")
	noPanic(t, stderr)
}

// TestSearchOnEmptyFile verifies that +/pattern on empty piped stdin does not crash.
func TestSearchOnEmptyFile(t *testing.T) {
	m := harness.New(t)
	_, stderr, _ := m.RunWithInput([]string{"+/pattern", "-e"}, "")
	noPanic(t, stderr)
}

// TestPatternOnEmptyFile verifies that +/test on an empty temp file does not crash.
func TestPatternOnEmptyFile(t *testing.T) {
	m := harness.New(t)
	_, stderr, _ := m.RunFile("", "+/test", "-e")
	noPanic(t, stderr)
}

// TestVeryLongSingleLine verifies that a single extremely long line does not crash.
func TestVeryLongSingleLine(t *testing.T) {
	m := harness.New(t)
	content := strings.Repeat("x", 10000) + "\n"
	_, stderr, _ := m.RunWithInput([]string{"-e"}, content)
	noPanic(t, stderr)
}
