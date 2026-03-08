// Package morex_test contains black-box end-to-end tests for the morex binary.
// Tests invoke the compiled binary directly and assert on its behaviour.
package morex_test

import (
	"os/exec"
	"testing"

	"github.com/serkanb/morex/qa/harness"
	"github.com/stretchr/testify/require"
)

func TestBinaryExists(t *testing.T) {
	binPath, err := harness.ResolveBinaryPath()
	if err != nil {
		t.Skipf("%v", err)
	}
	if _, err := exec.LookPath(binPath); err != nil {
		t.Skipf("morex binary not found: %v", err)
	}
}

func TestHelp(t *testing.T) {
	m := harness.New(t)
	stdout, stderr, code := m.RunWithInput([]string{"--help"}, "")
	require.Equal(t, 0, code, "morex --help should exit 0, stderr: %s", stderr)
	require.Contains(t, stdout+stderr, "morex", "help output should mention the binary name")
}
