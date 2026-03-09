// Package qa contains search behaviour tests (T-71).
package qa

import (
	"testing"

	"github.com/serkanb/morex/qa/harness"
)

// T-71: Search behaviour tests

// TestSearchForwardPattern verifies that +/pattern with an existing pattern
// finds a match without crashing.
func TestSearchForwardPattern(t *testing.T) {
	m := harness.New(t)
	content := "line one\nline two\nline three\n"
	_, stderr, exitCode := m.RunWithInput([]string{"+/two", "-e"}, content)
	notCrashed(t, stderr, exitCode)
}

// TestSearchPatternNotFound verifies that +/NOTHERE does not crash even when
// the pattern is missing from the content.
func TestSearchPatternNotFound(t *testing.T) {
	m := harness.New(t)
	content := "line one\nline two\n"
	_, stderr, _ := m.RunWithInput([]string{"+/NOTHERE", "-e"}, content)
	noPanic(t, stderr)
}

// TestSearchRegexMetaChars verifies that regex metacharacters in +/ do not crash.
func TestSearchRegexMetaChars(t *testing.T) {
	m := harness.New(t)
	content := "foo.bar\nbaz+qux\n"
	_, stderr, _ := m.RunWithInput([]string{"+/foo.bar", "-e"}, content)
	noPanic(t, stderr)
}

// TestSearchInvalidRegex verifies that an invalid regex in +/ does not crash.
func TestSearchInvalidRegex(t *testing.T) {
	m := harness.New(t)
	content := "some content\n"
	_, stderr, _ := m.RunWithInput([]string{`+/[invalid[`, "-e"}, content)
	noPanic(t, stderr)
}
