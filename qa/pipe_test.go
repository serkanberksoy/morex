// Package qa contains black-box pipe/stdin tests for the morex binary.
// morex is a TUI application; running it with a pipe as stdin may cause
// terminal-setup errors (not a real tty). These tests assert only that
// the binary does NOT panic — non-zero exit codes from terminal errors are
// acceptable outcomes.
package qa

import (
	"fmt"
	"os"
	"strings"
	"testing"
	"time"

	"github.com/serkanb/morex/qa/harness"
)

// TestPipeEmpty verifies that piping an empty string does not cause a panic.
func TestPipeEmpty(t *testing.T) {
	m := harness.New(t)
	m.Timeout = 500 * time.Millisecond
	_, stderr, _ := m.RunWithInput([]string{"-e"}, "")
	noPanic(t, stderr)
}

// TestPipeSmall verifies that piping 10 lines does not cause a panic.
func TestPipeSmall(t *testing.T) {
	m := harness.New(t)
	m.Timeout = 500 * time.Millisecond

	var sb strings.Builder
	for i := 1; i <= 10; i++ {
		fmt.Fprintf(&sb, "line %d: hello world\n", i)
	}
	_, stderr, _ := m.RunWithInput([]string{"-e"}, sb.String())
	noPanic(t, stderr)
}

// TestPipeLarge verifies that piping 10 000 lines completes within 5 seconds
// and does not cause a panic.
func TestPipeLarge(t *testing.T) {
	if os.Getenv("MOREX_PERF_TESTS") != "1" {
		t.Skip("skipped: set MOREX_PERF_TESTS=1 to run large pipe test")
	}
	m := harness.New(t)
	m.Timeout = 5 * time.Second

	var sb strings.Builder
	for i := 1; i <= 10000; i++ {
		fmt.Fprintf(&sb, "line %05d: the quick brown fox jumps over the lazy dog\n", i)
	}

	start := time.Now()
	_, stderr, _ := m.RunWithInput([]string{"-e"}, sb.String())
	elapsed := time.Since(start)

	noPanic(t, stderr)
	if elapsed >= 5*time.Second {
		t.Errorf("TestPipeLarge: expected completion within 5s, took %v", elapsed)
	} else {
		t.Logf("TestPipeLarge: completed in %v", elapsed)
	}
}

// TestPipeWithSearch verifies that piping content with a +/keyword search
// argument does not cause a panic.
func TestPipeWithSearch(t *testing.T) {
	m := harness.New(t)
	m.Timeout = 500 * time.Millisecond

	var sb strings.Builder
	for i := 1; i <= 50; i++ {
		if i == 25 {
			fmt.Fprintf(&sb, "line %d: keyword found here\n", i)
		} else {
			fmt.Fprintf(&sb, "line %d: ordinary content\n", i)
		}
	}

	_, stderr, _ := m.RunWithInput([]string{"-e", "+/keyword"}, sb.String())
	noPanic(t, stderr)
}
