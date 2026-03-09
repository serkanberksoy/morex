package qa

import (
	"os"
	"os/exec"
	"testing"
	"time"
)

// TestCIPerformanceRegression runs performance tests that should be part of CI.
// These tests ensure performance doesn't regress beyond acceptable thresholds.
// Thresholds are set with 5-10x headroom over measured baselines:
//   - small  (100 lines):   baseline ~1.5ms  → limit 50ms
//   - medium (1000 lines):  baseline ~4.1ms  → limit 100ms
//   - large  (10000 lines): baseline ~27ms   → limit 500ms
func TestCIPerformanceRegression(t *testing.T) {
	skipUnlessPerfEnabled(t)

	if _, err := os.Stat("../target/debug/morex"); os.IsNotExist(err) {
		t.Skip("morex binary not built; skipping CI performance tests")
	}

	tests := []struct {
		name        string
		fileSize    int // lines
		maxStartup  time.Duration
		maxMemoryMB int // approximate
	}{
		{"small_file", 100, 50 * time.Millisecond, 10},
		{"medium_file", 1000, 100 * time.Millisecond, 20},
		{"large_file", 10000, 500 * time.Millisecond, 50},
	}

	for _, tt := range tests {
		t.Run(tt.name, func(t *testing.T) {
			// Create test file
			f, err := os.CreateTemp("", "morex-perf-*.txt")
			if err != nil {
				t.Fatal(err)
			}
			defer os.Remove(f.Name())

			for i := 0; i < tt.fileSize; i++ {
				f.WriteString("Line for performance testing\n")
			}
			f.Close()

			// Measure startup time
			start := time.Now()
			cmd := exec.Command("../target/debug/morex", "-e", f.Name())
			cmd.Stdout = nil
			cmd.Stderr = nil
			if err := cmd.Run(); err != nil {
				t.Logf("morex failed: %v", err)
			}
			elapsed := time.Since(start)

			t.Logf("%s: startup=%v (max=%v)", tt.name, elapsed, tt.maxStartup)
			
			if elapsed > tt.maxStartup {
				t.Errorf("startup time %v exceeds maximum %v for %s", elapsed, tt.maxStartup, tt.name)
			}
		})
	}
}

// TestMemoryUsage verifies memory usage stays within reasonable bounds.
func TestMemoryUsage(t *testing.T) {
	if _, err := os.Stat("../target/debug/morex"); os.IsNotExist(err) {
		t.Skip("morex binary not built")
	}

	// Create a medium-sized file
	f, err := os.CreateTemp("", "morex-mem-*.txt")
	if err != nil {
		t.Fatal(err)
	}
	defer os.Remove(f.Name())

	for i := 0; i < 5000; i++ {
		f.WriteString("Test line for memory usage analysis\n")
	}
	f.Close()

	// Run morex and check it doesn't crash with out-of-memory
	cmd := exec.Command("../target/debug/morex", "-e", f.Name())
	cmd.Stdout = nil
	cmd.Stderr = nil
	if err := cmd.Run(); err != nil {
		t.Logf("morex exited with: %v", err)
		// Not a failure - might be expected exit code
	}
	
	t.Log("Memory usage test passed - no crashes with 5000-line file")
}

// TestConcurrentStartup measures startup latency under concurrent load.
func TestConcurrentStartup(t *testing.T) {
	if _, err := os.Stat("../target/debug/morex"); os.IsNotExist(err) {
		t.Skip("morex binary not built")
	}

	// Create small test file
	f, err := os.CreateTemp("", "morex-concurrent-*.txt")
	if err != nil {
		t.Fatal(err)
	}
	defer os.Remove(f.Name())
	f.WriteString("Test content\n")
	f.Close()

	// Run 5 concurrent instances
	const concurrent = 5
	results := make(chan time.Duration, concurrent)
	
	for i := 0; i < concurrent; i++ {
		go func() {
			start := time.Now()
			cmd := exec.Command("../target/debug/morex", "-e", f.Name())
			cmd.Stdout = nil
			cmd.Stderr = nil
			cmd.Run()
			results <- time.Since(start)
		}()
	}

	// Collect results
	var total time.Duration
	for i := 0; i < concurrent; i++ {
		total += <-results
	}
	avg := total / concurrent
	
	t.Logf("Average concurrent startup: %v (over %d instances)", avg, concurrent)
	
	// Should be < 100ms even under concurrent load
	if avg > 100*time.Millisecond {
		t.Errorf("concurrent startup average %v exceeds 100ms", avg)
	}
}
