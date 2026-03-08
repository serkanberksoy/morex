// Package harness provides shared helpers for black-box testing of the morex binary.
package harness

import (
	"bytes"
	"context"
	"fmt"
	"os"
	"os/exec"
	"path/filepath"
	"runtime"
	"strings"
	"testing"
	"time"
)

// MorEx wraps the morex binary path and provides helpers for running it in tests.
type MorEx struct {
	BinaryPath string
	Timeout    time.Duration
	t          *testing.T
}

// ResolveBinaryPath returns the absolute path to the morex binary without
// requiring a *testing.T. Returns an error if the binary cannot be located.
// Resolution order:
//  1. MOREX_BIN environment variable
//  2. ../target/debug/morex relative to the qa/ directory
func ResolveBinaryPath() (string, error) {
	bin := os.Getenv("MOREX_BIN")
	if bin == "" {
		_, thisFile, _, ok := runtime.Caller(0)
		if !ok {
			return "", fmt.Errorf("harness: could not determine source file location")
		}
		qaDir := filepath.Dir(filepath.Dir(thisFile))
		bin = filepath.Join(qaDir, "..", "target", "debug", "morex")
	}

	abs, err := filepath.Abs(bin)
	if err != nil {
		return "", fmt.Errorf("harness: could not resolve binary path %q: %w", bin, err)
	}

	if _, err := os.Stat(abs); os.IsNotExist(err) {
		return "", fmt.Errorf("harness: morex binary not found at %s — run `cargo build` from project root first", abs)
	}

	return abs, nil
}

// New creates a harness pointing at the morex binary.
// The test is skipped (not failed) if the binary has not been built yet.
func New(t *testing.T) *MorEx {
	t.Helper()

	abs, err := ResolveBinaryPath()
	if err != nil {
		// Skip rather than fail so the suite is still useful without a pre-built binary.
		t.Skipf("%v", err)
	}

	return &MorEx{
		BinaryPath: abs,
		Timeout:    2 * time.Second,
		t:          t,
	}
}

// RunWithInput runs morex with the given args and stdin content.
// Returns stdout, stderr, and the exit code.
// The process is killed after m.Timeout if it has not exited.
func (m *MorEx) RunWithInput(args []string, stdin string) (stdout, stderr string, exitCode int) {
	m.t.Helper()

	ctx, cancel := context.WithTimeout(context.Background(), m.Timeout)
	defer cancel()

	cmd := exec.CommandContext(ctx, m.BinaryPath, args...)
	cmd.Stdin = strings.NewReader(stdin)

	var outBuf, errBuf bytes.Buffer
	cmd.Stdout = &outBuf
	cmd.Stderr = &errBuf

	err := cmd.Run()

	stdout = outBuf.String()
	stderr = errBuf.String()

	if err == nil {
		exitCode = 0
		return
	}

	if exitErr, ok := err.(*exec.ExitError); ok {
		exitCode = exitErr.ExitCode()
		return
	}

	// Timeout or other execution error — treat as non-zero exit.
	exitCode = -1
	return
}

// RunFile runs morex on a temporary file containing content.
// flags are passed before the file path (e.g. "-e", "-s").
func (m *MorEx) RunFile(content string, flags ...string) (stdout, stderr string, exitCode int) {
	m.t.Helper()

	path := TempFile(m.t, content, ".txt")
	args := append(flags, path)
	return m.RunWithInput(args, "")
}

// TempFile creates a temporary file with the given content and extension.
// The file is registered for cleanup with t.Cleanup via t.TempDir.
func TempFile(t *testing.T, content string, ext string) string {
	t.Helper()

	f, err := os.CreateTemp(t.TempDir(), fmt.Sprintf("morex-test-*%s", ext))
	if err != nil {
		t.Fatalf("harness: could not create temp file: %v", err)
	}
	defer f.Close()

	if _, err := f.WriteString(content); err != nil {
		t.Fatalf("harness: could not write temp file: %v", err)
	}

	return f.Name()
}

// MeasureStartup returns the wall-clock duration for morex to start and exit
// when given the -e flag (exit-on-eof) with a file containing content.
// Terminal-setup errors in non-tty environments are ignored.
func (m *MorEx) MeasureStartup(content string) time.Duration {
	m.t.Helper()

	path := TempFile(m.t, content, ".txt")

	ctx, cancel := context.WithTimeout(context.Background(), m.Timeout)
	defer cancel()

	cmd := exec.CommandContext(ctx, m.BinaryPath, "-e", path)
	cmd.Stdin = strings.NewReader("")

	start := time.Now()
	_ = cmd.Run()
	return time.Since(start)
}

// IsPanic reports whether stderr output looks like a Rust panic trace.
func IsPanic(stderr string) bool {
	return strings.Contains(stderr, "thread '") && strings.Contains(stderr, "panicked at")
}
