use regex::Regex;
use std::ops::Range;

pub struct SearchState {
    pattern: Option<Regex>,
    pub matches: Vec<usize>,
    current: Option<usize>,
    pub origin: usize,
    /// Set to true by next()/prev() when the search wraps around.
    pub wrapped: bool,
}

impl SearchState {
    pub fn new() -> Self {
        Self {
            pattern: None,
            matches: Vec::new(),
            current: None,
            origin: 0,
            wrapped: false,
        }
    }

    pub fn set_pattern(&mut self, pat: &str, lines: &[String]) -> Result<(), regex::Error> {
        if pat.is_empty() {
            self.pattern = None;
            self.matches.clear();
            self.current = None;
            return Ok(());
        }

        let re = Regex::new(pat)?;
        self.matches = lines
            .iter()
            .enumerate()
            .filter_map(|(i, line)| if re.is_match(line) { Some(i) } else { None })
            .collect();
        self.pattern = Some(re);
        self.current = None;
        Ok(())
    }

    /// Returns the line index of the next match, wrapping around.
    pub fn next(&mut self) -> Option<usize> {
        if self.matches.is_empty() {
            self.wrapped = false;
            return None;
        }
        let len = self.matches.len();
        let (new_idx, did_wrap) = match self.current {
            None => (0, false),
            Some(i) => {
                let next = i + 1;
                if next >= len {
                    (0, true)
                } else {
                    (next, false)
                }
            }
        };
        self.wrapped = did_wrap;
        self.current = Some(new_idx);
        self.current.map(|i| self.matches[i])
    }

    /// Returns the line index of the previous match, wrapping around.
    pub fn prev(&mut self) -> Option<usize> {
        if self.matches.is_empty() {
            self.wrapped = false;
            return None;
        }
        let len = self.matches.len();
        let (new_idx, did_wrap) = match self.current {
            None => (len - 1, true),
            Some(i) => {
                if i == 0 {
                    (len - 1, true)
                } else {
                    (i - 1, false)
                }
            }
        };
        self.wrapped = did_wrap;
        self.current = Some(new_idx);
        self.current.map(|i| self.matches[i])
    }

    /// Record the current top-line as origin before starting a new search.
    pub fn reset_origin(&mut self, line: usize) {
        self.origin = line;
        self.current = None;
    }

    /// Returns the line index of the current match, if any.
    #[cfg(test)]
    pub fn current(&self) -> Option<usize> {
        self.current.map(|i| self.matches[i])
    }

    /// Returns true if the given line index has at least one match.
    pub fn matches_on_line(&self, line_idx: usize) -> bool {
        self.matches.binary_search(&line_idx).is_ok()
    }

    /// Returns a list of byte ranges with a bool indicating whether each range
    /// is a match span (true) or a non-match span (false).
    pub fn highlight_line(&self, line: &str, line_idx: usize) -> Vec<(Range<usize>, bool)> {
        let re = match &self.pattern {
            Some(r) => r,
            None => return vec![(0..line.len(), false)],
        };

        if !self.matches_on_line(line_idx) {
            return vec![(0..line.len(), false)];
        }

        let mut spans: Vec<(Range<usize>, bool)> = Vec::new();
        let mut pos = 0;

        for m in re.find_iter(line) {
            let start = m.start();
            let end = m.end();

            if pos < start {
                spans.push((pos..start, false));
            }
            spans.push((start..end, true));
            pos = end;
        }

        if pos < line.len() {
            spans.push((pos..line.len(), false));
        }

        if spans.is_empty() {
            spans.push((0..line.len(), false));
        }

        spans
    }

    pub fn has_pattern(&self) -> bool {
        self.pattern.is_some()
    }

    #[cfg(test)]
    pub fn pattern_str(&self) -> Option<&str> {
        self.pattern.as_ref().map(|r| r.as_str())
    }
}

impl Default for SearchState {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_lines(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn test_set_pattern_finds_matches() {
        let mut state = SearchState::new();
        let lines = make_lines(&["hello world", "foo bar", "hello again"]);
        state.set_pattern("hello", &lines).expect("valid regex");
        assert_eq!(state.matches, vec![0, 2]);
    }

    #[test]
    fn test_set_pattern_invalid_regex() {
        let mut state = SearchState::new();
        let lines = make_lines(&["hello"]);
        let result = state.set_pattern("[invalid", &lines);
        assert!(result.is_err());
    }

    #[test]
    fn test_next_wraps() {
        let mut state = SearchState::new();
        let lines = make_lines(&["aaa", "bbb", "aaa"]);
        state.set_pattern("aaa", &lines).expect("valid regex");
        // matches at [0, 2]; current starts at None so first next() → index 0
        assert_eq!(state.next(), Some(0));
        assert_eq!(state.next(), Some(2));
        assert_eq!(state.next(), Some(0)); // wraps
    }

    #[test]
    fn test_prev_wraps() {
        let mut state = SearchState::new();
        let lines = make_lines(&["aaa", "bbb", "aaa"]);
        state.set_pattern("aaa", &lines).unwrap();
        // current starts at None; prev should go to last match
        assert_eq!(state.prev(), Some(2)); // None treated as "before start" → wraps to last
        assert_eq!(state.prev(), Some(0));
    }

    #[test]
    fn test_pattern_str() {
        let mut state = SearchState::new();
        assert_eq!(state.pattern_str(), None);
        let lines = make_lines(&["hello"]);
        state.set_pattern("hello", &lines).unwrap();
        assert_eq!(state.pattern_str(), Some("hello"));
    }

    #[test]
    fn test_next_empty_matches() {
        let mut state = SearchState::new();
        let lines = make_lines(&["hello"]);
        state.set_pattern("zzz", &lines).unwrap();
        assert_eq!(state.next(), None);
    }

    #[test]
    fn test_matches_on_line() {
        let mut state = SearchState::new();
        let lines = make_lines(&["hello", "world"]);
        state.set_pattern("hello", &lines).unwrap();
        assert!(state.matches_on_line(0));
        assert!(!state.matches_on_line(1));
    }

    #[test]
    fn test_highlight_line_single_match() {
        let mut state = SearchState::new();
        let lines = make_lines(&["hello world"]);
        state.set_pattern("world", &lines).unwrap();
        let spans = state.highlight_line("hello world", 0);
        // expect: (0..6, false), (6..11, true)
        assert_eq!(spans.len(), 2);
        assert_eq!(spans[0], (0..6, false));
        assert_eq!(spans[1], (6..11, true));
    }

    #[test]
    fn test_highlight_line_no_match() {
        let mut state = SearchState::new();
        let lines = make_lines(&["hello", "world"]);
        state.set_pattern("hello", &lines).unwrap();
        // line_idx 1 has no match
        let spans = state.highlight_line("world", 1);
        assert_eq!(spans, vec![(0..5, false)]);
    }

    #[test]
    fn test_highlight_line_match_at_start() {
        let mut state = SearchState::new();
        let lines = make_lines(&["hello world"]);
        state.set_pattern("hello", &lines).unwrap();
        let spans = state.highlight_line("hello world", 0);
        assert_eq!(spans[0], (0..5, true));
        assert_eq!(spans[1], (5..11, false));
    }

    #[test]
    fn test_reset_origin() {
        let mut state = SearchState::new();
        state.reset_origin(42);
        assert_eq!(state.origin, 42);
    }

    // T-04: verify reset_origin clears current match index
    // -- T-87: wrap detection ------------------------------------------------

    #[test]
    fn test_search_wrap_detected() {
        let mut state = SearchState::new();
        let lines = make_lines(&["aaa", "bbb", "aaa"]);
        state.set_pattern("aaa", &lines).expect("valid regex");
        // matches at [0, 2]
        assert_eq!(state.next(), Some(0));
        assert!(!state.wrapped, "first next should not wrap");
        assert_eq!(state.next(), Some(2));
        assert!(!state.wrapped, "second next should not wrap");
        assert_eq!(state.next(), Some(0));
        assert!(state.wrapped, "third next should wrap");
    }

    #[test]
    fn test_reset_origin_clears_current() {
        let mut state = SearchState::new();
        let lines = make_lines(&["aaa", "bbb", "aaa"]);
        state.set_pattern("aaa", &lines).unwrap();
        // Advance to a match
        assert_eq!(state.next(), Some(0));
        assert_eq!(state.current(), Some(0));
        // reset_origin should clear current back to None
        state.reset_origin(5);
        assert_eq!(state.current(), None);
        assert_eq!(state.origin, 5);
        // After reset, next() should start from the beginning again
        assert_eq!(state.next(), Some(0));
    }

    // -- T-67: highlight_line edge cases --------------------------------------

    #[test]
    fn test_highlight_line_multiple_matches() {
        let mut state = SearchState::new();
        // Line contains "ab" three times; set pattern against that line
        let lines = make_lines(&["ab-ab-ab"]);
        state.set_pattern("ab", &lines).unwrap();
        let spans = state.highlight_line("ab-ab-ab", 0);
        // Count highlighted spans (bool == true)
        let match_count = spans.iter().filter(|(_, is_match)| *is_match).count();
        assert_eq!(
            match_count, 3,
            "expected 3 highlighted regions, got: {:?}",
            spans
        );
    }

    #[test]
    fn test_highlight_line_match_at_end() {
        let mut state = SearchState::new();
        let lines = make_lines(&["at the end"]);
        state.set_pattern("end", &lines).unwrap();
        let spans = state.highlight_line("at the end", 0);
        // The last span should be a match
        let last = spans.last().expect("spans must be non-empty");
        assert!(last.1, "last span should be a match, got: {:?}", spans);
        // The matched range should cover the last 3 bytes ("end")
        let line = "at the end";
        assert_eq!(last.0.end, line.len(), "match should extend to end of line");
    }

    #[test]
    fn test_highlight_line_full_line_match() {
        let mut state = SearchState::new();
        let lines = make_lines(&["hello"]);
        state.set_pattern("hello", &lines).unwrap();
        let spans = state.highlight_line("hello", 0);
        // Should be exactly one span covering the whole line, marked as a match
        assert_eq!(spans.len(), 1, "full match should produce exactly one span");
        assert_eq!(spans[0], (0..5, true));
    }

    #[test]
    fn test_highlight_line_unicode_safe() {
        let mut state = SearchState::new();
        let lines = make_lines(&["visit café today"]);
        state.set_pattern("café", &lines).unwrap();
        // Must not panic; result must be non-empty
        let spans = state.highlight_line("visit café today", 0);
        assert!(
            !spans.is_empty(),
            "unicode match must return non-empty spans"
        );
        let match_count = spans.iter().filter(|(_, is_match)| *is_match).count();
        assert_eq!(match_count, 1, "should find exactly one unicode match");
    }
}
