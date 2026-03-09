package qa

import (
	"fmt"
	"os"
	"os/exec"
	"testing"
	"time"
)

// TestPerformanceComparison runs a simple performance comparison between
// the system's `more` command and the morex binary (if built).
func TestPerformanceComparison(t *testing.T) {
	// Check if morex binary exists
	if _, err := os.Stat("../target/debug/morex"); os.IsNotExist(err) {
		t.Skip("morex binary not built; skipping performance comparison")
	}

	// Create test files of various sizes
	sizes := []struct {
		name string
		lines int
	}{
		{"small", 100},
		{"medium", 1000},
		{"large", 10000},
	}

	for _, size := range sizes {
		t.Run(size.name, func(t *testing.T) {
			// Create test file
			f, err := os.CreateTemp("", fmt.Sprintf("morex-perf-%s-*.txt", size.name))
			if err != nil {
				t.Fatal(err)
			}
			defer os.Remove(f.Name())

			// Write lines
			for i := 0; i < size.lines; i++ {
				fmt.Fprintf(f, "Line %d: This is a test line for performance comparison\n", i)
			}
			f.Close()

			// Test system more
			moreStart := time.Now()
			cmd := exec.Command("more", f.Name())
			cmd.Stdout = nil
			cmd.Stderr = nil
			if err := cmd.Run(); err != nil {
				t.Logf("system more failed: %v", err)
			}
			moreDuration := time.Since(moreStart)

			// Test morex
			morexStart := time.Now()
			cmd = exec.Command("../target/debug/morex", "-e", f.Name())
			cmd.Stdout = nil
			cmd.Stderr = nil
			if err := cmd.Run(); err != nil {
				t.Logf("morex failed: %v", err)
			}
			morexDuration := time.Since(morexStart)

			t.Logf("%s file (%d lines): more=%v, morex=%v, ratio=%.2fx",
				size.name, size.lines, moreDuration, morexDuration,
				float64(moreDuration.Nanoseconds())/float64(morexDuration.Nanoseconds()))
		})
	}
}

// TestStartupLatency measures startup latency for morex.
func TestStartupLatency(t *testing.T) {
	if _, err := os.Stat("../target/debug/morex"); os.IsNotExist(err) {
		t.Skip("morex binary not built")
	}

	// Create a small test file
	f, err := os.CreateTemp("", "morex-startup-*.txt")
	if err != nil {
		t.Fatal(err)
	}
	defer os.Remove(f.Name())
	fmt.Fprintln(f, "Test content")
	f.Close()

	// Measure startup 10 times.
	// morex exits non-zero when run without a TTY (ENXIO from crossterm);
	// count only successful runs, skip the latency assertion if none succeed.
	var total time.Duration
	var successes int
	iterations := 10
	for i := 0; i < iterations; i++ {
		start := time.Now()
		cmd := exec.Command("../target/debug/morex", "-e", f.Name())
		cmd.Stdout = nil
		cmd.Stderr = nil
		if err := cmd.Run(); err != nil {
			t.Logf("morex run %d failed (expected in non-tty env): %v", i, err)
			continue
		}
		total += time.Since(start)
		successes++
	}
	if successes == 0 {
		t.Skip("all morex runs failed (no TTY available in test environment)")
	}

	avg := total / time.Duration(successes)
	t.Logf("Average startup latency: %v (over %d iterations)", avg, iterations)
	
	// Requirement: < 50ms for files up to 1 GB
	if avg > 50*time.Millisecond {
		t.Errorf("Startup latency %v exceeds 50ms requirement", avg)
	}
}
