use clap::Parser;
use std::path::PathBuf;

/// morex — a fast Linux pager with vi-style search and Markdown rendering
#[derive(Parser, Debug, Clone)]
#[command(name = "morex", version, about)]
pub struct Cli {
    /// Suppress bell on invalid input (silent mode)
    #[arg(short = 'd', long = "silent")]
    pub silent: bool,

    /// Do not treat form feeds (^L) as page breaks
    #[arg(short = 'l', long = "logical")]
    pub logical: bool,

    /// Exit immediately at end of file
    #[arg(short = 'e', long = "exit-on-eof")]
    pub exit_on_eof: bool,

    /// Do not pause at end of each file (count lines)
    #[arg(short = 'f', long = "no-pause")]
    pub no_pause: bool,

    /// Print over the current screen (no alternate screen)
    #[arg(short = 'p', long = "print-over")]
    pub print_over: bool,

    /// Clear screen before printing each page
    #[arg(short = 'c', long = "clean-print")]
    pub clean_print: bool,

    /// Squeeze consecutive blank lines into one
    #[arg(short = 's', long = "squeeze-blank")]
    pub squeeze_blank: bool,

    /// Set the number of lines per screenful
    #[arg(short = 'n', long = "lines", value_name = "LINES")]
    pub lines: Option<u16>,

    /// Force Markdown rendering
    #[arg(short = 'm', long = "markdown")]
    pub markdown: bool,

    /// Disable Markdown rendering even for .md files
    #[arg(long = "no-markdown")]
    pub no_markdown: bool,

    /// Files to display (reads stdin if empty)
    pub files: Vec<PathBuf>,

    // These fields are set manually before clap parsing, not parsed by clap.
    /// Start at line matching this pattern (from +/pattern arg)
    #[arg(skip)]
    pub start_pattern: Option<String>,

    /// Start at this line number (from +linenum arg)
    #[arg(skip)]
    pub start_line: Option<usize>,
}

/// Pre-process raw args: extract +/pattern and +linenum entries, returning
/// the cleaned arg list (suitable for clap) plus the extracted values.
pub fn extract_positional_args(args: Vec<String>) -> (Vec<String>, Option<String>, Option<usize>) {
    let mut cleaned: Vec<String> = Vec::new();
    let mut start_pattern: Option<String> = None;
    let mut start_line: Option<usize> = None;

    for arg in args {
        if let Some(pat) = arg.strip_prefix("+/") {
            start_pattern = Some(pat.to_string());
        } else if let Some(num_str) = arg.strip_prefix('+') {
            if let Ok(n) = num_str.parse::<usize>() {
                start_line = Some(n);
            } else {
                // Not a numeric offset, pass through
                cleaned.push(arg);
            }
        } else {
            cleaned.push(arg);
        }
    }

    (cleaned, start_pattern, start_line)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_extract_pattern() {
        let args = vec![
            "morex".to_string(),
            "+/hello".to_string(),
            "file.txt".to_string(),
        ];
        let (cleaned, pat, line) = extract_positional_args(args);
        assert_eq!(cleaned, vec!["morex", "file.txt"]);
        assert_eq!(pat, Some("hello".to_string()));
        assert!(line.is_none());
    }

    #[test]
    fn test_extract_line() {
        let args = vec![
            "morex".to_string(),
            "+42".to_string(),
            "file.txt".to_string(),
        ];
        let (cleaned, pat, line) = extract_positional_args(args);
        assert_eq!(cleaned, vec!["morex", "file.txt"]);
        assert!(pat.is_none());
        assert_eq!(line, Some(42));
    }

    #[test]
    fn test_no_special_args() {
        let args = vec![
            "morex".to_string(),
            "-s".to_string(),
            "file.txt".to_string(),
        ];
        let (cleaned, pat, line) = extract_positional_args(args);
        assert_eq!(cleaned, vec!["morex", "-s", "file.txt"]);
        assert!(pat.is_none());
        assert!(line.is_none());
    }
}
