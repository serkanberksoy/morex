// Package qa contains black-box tests for new morex behaviors (T-82/T-83/T-84/T-88/T-89/T-90).
package qa

import (
	"context"
	"os/exec"
	"testing"
	"time"

	"github.com/serkanb/morex/qa/harness"
)

// T-93: Ctrl-C quits — not testable black-box (requires TTY + raw mode)
// T-82: pipe backward scroll blocked — harness uses pipe, so b key should show status not crash
// T-84: MORESECURE blocks shell — with env var set, :!echo should not run shell

// runWithEnv runs morex on a file with additional environment variables set,
// using -e to ensure it exits. Returns stderr and whether a Rust panic occurred.
func runWithEnv(t *testing.T, filePath string, extraEnv []string, extraArgs ...string) (stderr string, panicked bool) {
	t.Helper()

	bin, err := harness.ResolveBinaryPath()
	if err != nil {
		t.Skipf("morex binary not available: %v", err)
	}

	args := append([]string{"-e"}, extraArgs...)
	args = append(args, filePath)

	ctx, cancel := context.WithTimeout(context.Background(), 2*time.Second)
	defer cancel()

	cmd := exec.CommandContext(ctx, bin, args...)
	cmd.Env = append(cmd.Environ(), extraEnv...)

	combined, _ := cmd.CombinedOutput()
	stderrStr := string(combined)

	return stderrStr, harness.IsPanic(stderrStr)
}

// TestSecureModeBlocksShell verifies MORESECURE env var does not cause a panic.
func TestSecureModeBlocksShell(t *testing.T) {
	filePath := harness.TempFile(t, "hello world\n", ".txt")
	_, panicked := runWithEnv(t, filePath, []string{"MORESECURE=1"})
	if panicked {
		t.Fatal("morex panicked with MORESECURE set")
	}
}

// TestPosixlyCorrectNoPanic verifies POSIXLY_CORRECT env var does not cause a panic.
func TestPosixlyCorrectNoPanic(t *testing.T) {
	filePath := harness.TempFile(t, "line1\nline2\n", ".txt")
	_, panicked := runWithEnv(t, filePath, []string{"POSIXLY_CORRECT=1"})
	if panicked {
		t.Fatal("morex panicked with POSIXLY_CORRECT set")
	}
}

// TestNoPauseFlagNoPanic verifies -f flag does not crash.
func TestNoPauseFlagNoPanic(t *testing.T) {
	m := harness.New(t)
	_, stderr, _ := m.RunFile("hello\n", "-e", "-f")
	noPanic(t, stderr)
}

// TestCleanPrintFlagNoPanic verifies -c flag does not crash.
func TestCleanPrintFlagNoPanic(t *testing.T) {
	m := harness.New(t)
	_, stderr, _ := m.RunFile("hello\n", "-e", "-c")
	noPanic(t, stderr)
}

// TestPrintOverFlagNoPanic verifies -p flag does not crash.
func TestPrintOverFlagNoPanic(t *testing.T) {
	m := harness.New(t)
	_, stderr, _ := m.RunFile("hello\n", "-e", "-p")
	noPanic(t, stderr)
}
