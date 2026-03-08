// Package qa contains performance / startup latency tests for the morex binary.
// All timings are wall-clock measurements of the full process lifecycle
// (fork → exec → terminal setup attempt → exit).
//
// Note: morex attempts to enable raw terminal mode at startup. In a non-tty
// environment (CI pipes) this will fail quickly, which means startup times
// measured here reflect the overhead of process creation + binary initialisation
// rather than TUI rendering. That is the signal we want for regression testing.
package qa

import (
	"context"
	"fmt"
	"os"
	"os/exec"
	"sort"
	"strings"
	"testing"
	"time"

	"github.com/serkanb/morex/qa/harness"
)

// generateLines returns a string with n lines of text.
func generateLines(n int) string {
	var sb strings.Builder
	sb.Grow(n * 50)
	for i := 1; i <= n; i++ {
		fmt.Fprintf(&sb, "line %06d: the quick brown fox jumps over the lazy dog\n", i)
	}
	return sb.String()
}

// p50 returns the median (p50) of a slice of durations.
// The slice must be non-empty; it is sorted in place.
func p50(durations []time.Duration) time.Duration {
	sort.Slice(durations, func(i, j int) bool { return durations[i] < durations[j] })
	return durations[len(durations)/2]
}

// runTimed runs the morex binary with -e on filePath and returns the wall-clock
// duration. Non-zero exits (e.g. terminal setup failure in non-tty) are ignored.
func runTimed(binPath, filePath string, timeout time.Duration) time.Duration {
	ctx, cancel := context.WithTimeout(context.Background(), timeout)
	defer cancel()

	cmd := exec.CommandContext(ctx, binPath, "-e", filePath)
	cmd.Stdin = strings.NewReader("")

	start := time.Now()
	_ = cmd.Run()
	return time.Since(start)
}

// skipUnlessPerfEnabled skips the calling test unless MOREX_PERF_TESTS=1 is set.
// These tests spawn multiple morex subprocesses with long timeouts and are too
// heavy for normal development iteration. Run them in CI or on demand:
//
//	MOREX_PERF_TESTS=1 go test ./... -v -timeout 120s
func skipUnlessPerfEnabled(t *testing.T) {
	t.Helper()
	if os.Getenv("MOREX_PERF_TESTS") != "1" {
		t.Skip("skipped: set MOREX_PERF_TESTS=1 to run performance tests")
	}
}

// TestStartupTime_SmallFile asserts that morex starts and exits in < 100 ms (p50)
// when given a 100-line file.
func TestStartupTime_SmallFile(t *testing.T) {
	skipUnlessPerfEnabled(t)
	m := harness.New(t)
	content := generateLines(100)

	const runs = 5
	const limit = 100 * time.Millisecond

	samples := make([]time.Duration, runs)
	for i := 0; i < runs; i++ {
		samples[i] = m.MeasureStartup(content)
		t.Logf("run %d: %v", i+1, samples[i])
	}

	median := p50(samples)
	t.Logf("p50 startup time (100-line file): %v", median)

	if median >= limit {
		t.Errorf("startup p50 %v exceeds limit %v for 100-line file", median, limit)
	}
}

// TestStartupTime_MediumFile asserts that morex starts and exits in < 500 ms (p50)
// when given a 10 000-line file.
func TestStartupTime_MediumFile(t *testing.T) {
	skipUnlessPerfEnabled(t)
	m := harness.New(t)
	content := generateLines(10000)

	const runs = 5
	const limit = 500 * time.Millisecond

	samples := make([]time.Duration, runs)
	for i := 0; i < runs; i++ {
		samples[i] = m.MeasureStartup(content)
		t.Logf("run %d: %v", i+1, samples[i])
	}

	median := p50(samples)
	t.Logf("p50 startup time (10 000-line file): %v", median)

	if median >= limit {
		t.Errorf("startup p50 %v exceeds limit %v for 10 000-line file", median, limit)
	}
}

// TestStartupTime_LargeFile asserts that morex starts and exits in < 2000 ms (p50)
// when given a 100 000-line file.
func TestStartupTime_LargeFile(t *testing.T) {
	skipUnlessPerfEnabled(t)
	m := harness.New(t)
	m.Timeout = 5 * time.Second
	content := generateLines(100000)

	const runs = 5
	const limit = 2000 * time.Millisecond

	samples := make([]time.Duration, runs)
	for i := 0; i < runs; i++ {
		samples[i] = m.MeasureStartup(content)
		t.Logf("run %d: %v", i+1, samples[i])
	}

	median := p50(samples)
	t.Logf("p50 startup time (100 000-line file): %v", median)

	if median >= limit {
		t.Errorf("startup p50 %v exceeds limit %v for 100 000-line file", median, limit)
	}
}

// BenchmarkStartup measures the startup latency of morex on a small (100-line)
// file. Run with: go test -bench=BenchmarkStartup -benchtime=5s ./...
func BenchmarkStartup(b *testing.B) {
	binPath, err := harness.ResolveBinaryPath()
	if err != nil {
		b.Skip(err)
	}

	content := generateLines(100)

	f, err := os.CreateTemp(b.TempDir(), "morex-bench-*.txt")
	if err != nil {
		b.Fatalf("could not create bench temp file: %v", err)
	}
	if _, err := f.WriteString(content); err != nil {
		b.Fatalf("could not write bench temp file: %v", err)
	}
	filePath := f.Name()
	f.Close()

	b.ResetTimer()

	for i := 0; i < b.N; i++ {
		_ = runTimed(binPath, filePath, 2*time.Second)
	}
}
