// Package qa contains multi-file navigation tests (T-73).
package qa

import (
	"os/exec"
	"testing"

	"github.com/serkanb/morex/qa/harness"
)

// T-73: Multi-file navigation

// TestMultipleFilesLoad verifies that morex file1 file2 does not crash.
func TestMultipleFilesLoad(t *testing.T) {
	bin, err := harness.ResolveBinaryPath()
	if err != nil {
		t.Skipf("morex binary not found: %v", err)
	}

	f1 := harness.TempFile(t, "file one content\nmore content here\n", ".txt")
	f2 := harness.TempFile(t, "file two content\nyet more content\n", ".txt")

	out, err := exec.Command(bin, f1, f2, "-e").CombinedOutput()
	_ = err // non-zero exit acceptable (tty setup in CI)
	stderr := string(out)
	if harness.IsPanic(stderr) {
		t.Fatalf("panic with multiple files:\n%s", stderr)
	}
}

// TestMultipleFilesOneNonexistent verifies that morex with one good and one
// nonexistent file does not crash.
func TestMultipleFilesOneNonexistent(t *testing.T) {
	bin, err := harness.ResolveBinaryPath()
	if err != nil {
		t.Skipf("morex binary not found: %v", err)
	}

	f1 := harness.TempFile(t, "first file\n", ".txt")

	out, _ := exec.Command(bin, f1, "nonexistent_file_xyz_9999.txt", "-e").CombinedOutput()
	stderr := string(out)
	if harness.IsPanic(stderr) {
		t.Fatalf("panic with one missing file:\n%s", stderr)
	}
}
