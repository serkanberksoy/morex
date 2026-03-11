use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::text::Line;

use crate::buffer::Buffer;
use crate::cli::Cli;
use crate::search::SearchState;

#[derive(Debug, Clone, PartialEq)]
pub enum Mode {
    Normal,
    Search,
    Command,
}

#[derive(Debug, Clone)]
pub enum LastCmd {
    None,
    ScrollDown(usize),
    ScrollUp(usize),
    HalfDown,
    HalfUp,
    SearchNext(usize),
    SearchPrev(usize),
}

pub struct App {
    pub buffers: Vec<Buffer>,
    pub file_idx: usize,
    pub top_line: usize,
    pub viewport_height: usize,
    pub viewport_width: usize,
    pub search: SearchState,
    pub search_input: String,
    pub mode: Mode,
    pub status_msg: Option<String>,
    pub pending_count: String,
    pub last_cmd: LastCmd,
    pub quit: bool,
    pub exit_on_eof: bool,
    #[allow(dead_code)]
    pub squeeze_blank: bool,
    pub is_markdown: bool,
    pub command_input: String,
    pub silent: bool,
    /// Lazily populated rendered markdown lines (only used when is_markdown).
    pub markdown_cache: Option<Vec<Line<'static>>>,
    /// First source line index covered by `markdown_cache` (0 for small files,
    /// `top_line.saturating_sub(50)` for large-file windows).
    pub markdown_cache_start: usize,
    /// True when input came from a pipe (stdin); backward scroll is disabled.
    pub is_pipe: bool,
    /// True when MORESECURE or PAGERSECURE env var is set.
    pub secure_mode: bool,
    /// Count to use when jumping to Nth search match.
    pub search_count: usize,
    /// Auto-advance to next file at EOF (from -f / --no-pause flag).
    pub no_pause: bool,
    /// Skip alternate screen (from -p / --print-over flag).
    #[allow(dead_code)]
    pub print_over: bool,
    /// Clear screen before each page draw (from -c / --clean-print flag).
    pub clean_print: bool,
}

impl App {
    pub fn new(buffers: Vec<Buffer>, config: &Cli) -> Self {
        Self {
            buffers,
            file_idx: 0,
            top_line: 0,
            viewport_height: 24,
            viewport_width: 80,
            search: SearchState::new(),
            search_input: String::new(),
            mode: Mode::Normal,
            status_msg: None,
            pending_count: String::new(),
            last_cmd: LastCmd::None,
            quit: false,
            exit_on_eof: config.exit_on_eof,
            squeeze_blank: config.squeeze_blank,
            is_markdown: false,
            command_input: String::new(),
            silent: config.silent,
            markdown_cache: None,
            markdown_cache_start: 0,
            is_pipe: false,
            secure_mode: false,
            search_count: 1,
            no_pause: config.no_pause,
            print_over: config.print_over,
            clean_print: config.clean_print,
        }
    }

    /// Populate `markdown_cache` if `is_markdown` and the cache is empty.
    /// Call this once per event-loop iteration before `terminal.draw()`.
    /// For large files (> 1000 lines), only render visible portion for performance.
    pub fn ensure_markdown_rendered(&mut self) {
        if !self.is_markdown {
            return;
        }

        // T-58: Invalidate the cache when top_line has scrolled outside the cached window.
        if let Some(ref cache) = self.markdown_cache {
            let cache_end = self.markdown_cache_start + cache.len();
            let view_end = self.top_line + self.viewport_height;
            let window_ok = self.top_line >= self.markdown_cache_start && view_end <= cache_end;
            if !window_ok {
                self.markdown_cache = None;
            }
        }

        if self.markdown_cache.is_none() {
            let lines = self.current_buffer().lines.clone();
            let vw = self.viewport_width;

            // Optimization: for large files, only render visible portion
            const LARGE_FILE_THRESHOLD: usize = 1000;
            if lines.len() > LARGE_FILE_THRESHOLD {
                // Calculate visible range with some padding for smooth scrolling.
                // T-57: record `cache_start` so ui.rs can compute the correct slice offset.
                let start = self.top_line.saturating_sub(50);
                let end = (self.top_line + self.viewport_height + 50).min(lines.len());
                let visible_lines = &lines[start..end];
                self.markdown_cache_start = start;
                self.markdown_cache = Some(crate::markdown::render(visible_lines, vw));
            } else {
                self.markdown_cache_start = 0;
                self.markdown_cache = Some(crate::markdown::render(&lines, vw));
            }
        }
    }

    pub fn current_buffer(&self) -> &Buffer {
        self.buffers.get(self.file_idx).unwrap_or_else(|| {
            panic!(
                "file_idx {} out of bounds (buffers len {})",
                self.file_idx,
                self.buffers.len()
            )
        })
    }

    fn total_lines(&self) -> usize {
        self.current_buffer().lines.len()
    }

    /// Maximum value for top_line so that a full viewport of content is visible.
    fn max_top(&self) -> usize {
        let total = self.total_lines();
        total.saturating_sub(self.viewport_height)
    }

    pub fn scroll_down(&mut self, n: usize) {
        let new_top = self.top_line.saturating_add(n);
        self.top_line = new_top.min(self.max_top());
    }

    pub fn scroll_up(&mut self, n: usize) {
        self.top_line = self.top_line.saturating_sub(n);
    }

    pub fn scroll_half_down(&mut self) {
        let half = (self.viewport_height / 2).max(1);
        self.scroll_down(half);
    }

    pub fn scroll_half_up(&mut self) {
        let half = (self.viewport_height / 2).max(1);
        self.scroll_up(half);
    }

    pub fn skip_lines(&mut self, n: usize) {
        self.scroll_down(n);
    }

    pub fn skip_screens(&mut self, n: usize) {
        self.scroll_down(n * self.viewport_height);
    }

    pub fn jump_to_line(&mut self, n: usize) {
        self.top_line = n.min(self.max_top());
    }

    pub fn next_file(&mut self, n: usize) {
        let target = (self.file_idx + n).min(self.buffers.len().saturating_sub(1));
        if target != self.file_idx {
            self.file_idx = target;
            self.top_line = 0;
            self.markdown_cache = None;
        }
    }

    pub fn prev_file(&mut self, n: usize) {
        let prev = self.file_idx.saturating_sub(n);
        if prev != self.file_idx {
            self.file_idx = prev;
            self.top_line = 0;
            self.markdown_cache = None;
        }
    }

    pub fn at_eof(&self) -> bool {
        let total = self.total_lines();
        if total == 0 {
            return true;
        }
        self.top_line + self.viewport_height >= total
    }

    pub fn handle_search_char(&mut self, c: char) {
        self.search_input.push(c);
    }

    pub fn commit_search(&mut self) {
        let pat = self.search_input.clone();
        self.search.reset_origin(self.top_line);
        // Clone lines to avoid simultaneous mutable + immutable borrow of self
        let lines: Vec<String> = self.current_buffer().lines.clone();
        match self.search.set_pattern(&pat, &lines) {
            Ok(()) => {
                if let Some(line) = self.search.next() {
                    self.jump_to_line(line);
                    // Jump to Nth match (search_count already consumed 1)
                    let remaining = self.search_count.saturating_sub(1);
                    if remaining > 0 {
                        self.search_next(remaining);
                    }
                } else if !pat.is_empty() {
                    self.status_msg = Some(format!("Pattern not found: {}", pat));
                }
                self.search_count = 1;
            }
            Err(e) => {
                self.status_msg = Some(format!("Invalid regex: {}", e));
            }
        }
        self.search.wrapped = false;
        self.mode = Mode::Normal;
    }

    pub fn search_next(&mut self, n: usize) {
        for _ in 0..n {
            if let Some(line) = self.search.next() {
                self.jump_to_line(line);
                if self.search.wrapped {
                    self.status_msg = Some("search wrapped".to_string());
                }
            } else {
                self.status_msg = Some("No search pattern".to_string());
                break;
            }
        }
    }

    pub fn search_prev(&mut self, n: usize) {
        for _ in 0..n {
            if let Some(line) = self.search.prev() {
                self.jump_to_line(line);
                if self.search.wrapped {
                    self.status_msg = Some("search wrapped".to_string());
                }
            } else {
                self.status_msg = Some("No search pattern".to_string());
                break;
            }
        }
    }

    pub fn jump_to_search_origin(&mut self) {
        let origin = self.search.origin;
        self.jump_to_line(origin);
    }

    /// Parses pending_count as usize, resets it, and returns 1 if empty.
    pub fn get_count(&mut self) -> usize {
        let s = std::mem::take(&mut self.pending_count);
        if s.is_empty() {
            1
        } else {
            s.parse::<usize>().unwrap_or(1)
        }
    }

    fn percent(&self) -> u64 {
        let total = self.total_lines();
        if total == 0 {
            return 100;
        }
        let bottom = (self.top_line + self.viewport_height).min(total);
        ((bottom as u64) * 100 / total as u64).min(100)
    }

    fn status_normal(&self) -> String {
        let name = self.current_buffer().name();
        let total = self.total_lines();
        let current_line = self.top_line + 1;
        let pct = self.percent();
        if self.buffers.len() > 1 {
            format!(
                "[{}/{}] {}  Line {}/{}  ({}%)",
                self.file_idx + 1,
                self.buffers.len(),
                name,
                current_line,
                total,
                pct,
            )
        } else {
            format!("{}  Line {}/{}  ({}%)", name, current_line, total, pct)
        }
    }

    pub fn handle_key(&mut self, key: KeyEvent) {
        // Ctrl-C always quits regardless of mode
        if key.code == KeyCode::Char('c') && key.modifiers.contains(KeyModifiers::CONTROL) {
            self.quit = true;
            return;
        }
        match self.mode {
            Mode::Normal => self.handle_normal_key(key),
            Mode::Search => self.handle_search_key(key),
            Mode::Command => self.handle_command_key(key),
        }
    }

    fn handle_normal_key(&mut self, key: KeyEvent) {
        // Digits accumulate the count prefix without clearing status
        if let KeyCode::Char(c @ '0'..='9') = key.code {
            self.pending_count.push(c);
            return;
        }

        // Clear one-shot status messages on any non-digit key
        self.status_msg = None;

        if self.handle_scroll_key(key) {
            return;
        }
        if self.handle_search_shortcuts(key) {
            return;
        }
        self.handle_misc_key(key);
    }

    /// Handle scrolling and navigation keys. Returns true if the key was consumed.
    fn handle_scroll_key(&mut self, key: KeyEvent) -> bool {
        match key.code {
            // Scroll down one page (space always by pages; z with count resizes viewport)
            KeyCode::Char(' ') => {
                let count = self.get_count();
                let n = count * self.viewport_height;
                self.last_cmd = LastCmd::ScrollDown(n);
                self.scroll_down(n);
            }

            // z: if count set, resize viewport to count lines then scroll; else one page
            KeyCode::Char('z') => {
                let count_str = self.pending_count.clone();
                if !count_str.is_empty() {
                    let new_height = self.get_count().max(1);
                    self.viewport_height = new_height;
                    let n = new_height;
                    self.last_cmd = LastCmd::ScrollDown(n);
                    self.scroll_down(n);
                } else {
                    let count = self.get_count();
                    let n = count * self.viewport_height;
                    self.last_cmd = LastCmd::ScrollDown(n);
                    self.scroll_down(n);
                }
            }

            // Scroll down one line
            KeyCode::Enter => {
                let count = self.get_count();
                self.last_cmd = LastCmd::ScrollDown(count);
                self.scroll_down(count);
            }

            // Half page down (also Ctrl-D)
            KeyCode::Char('d') => {
                let count_str = self.pending_count.clone();
                if count_str.is_empty() {
                    self.last_cmd = LastCmd::HalfDown;
                    self.scroll_half_down();
                } else {
                    let n = self.get_count();
                    self.last_cmd = LastCmd::ScrollDown(n);
                    self.scroll_down(n);
                }
            }

            // Scroll up one page (blocked for pipes)
            KeyCode::Char('b') => {
                if self.is_pipe {
                    self.pending_count = String::new();
                    self.status_msg = Some("Cannot scroll backward through a pipe".to_string());
                    return true;
                }
                let count = self.get_count();
                let n = count * self.viewport_height;
                self.last_cmd = LastCmd::ScrollUp(n);
                self.scroll_up(n);
            }

            // Ctrl-U or u: half page up (blocked for pipes)
            KeyCode::Char('u') => {
                if self.is_pipe {
                    self.pending_count = String::new();
                    self.status_msg = Some("Cannot scroll backward through a pipe".to_string());
                    return true;
                }
                self.last_cmd = LastCmd::HalfUp;
                self.scroll_half_up();
            }

            // Skip screens forward
            KeyCode::Char('f') => {
                let count = self.get_count();
                self.skip_screens(count);
            }

            // Skip lines forward
            KeyCode::Char('s') => {
                let count = self.get_count();
                self.skip_lines(count);
            }

            // Jump to beginning
            KeyCode::Char('g') | KeyCode::Char('<') => {
                self.pending_count = String::new();
                self.jump_to_line(0);
            }

            // Jump to end
            KeyCode::Char('G') | KeyCode::Char('>') => {
                self.pending_count = String::new();
                let target = self.max_top();
                self.jump_to_line(target);
            }

            _ => return false,
        }
        true
    }

    /// Handle search-related keys in normal mode. Returns true if the key was consumed.
    fn handle_search_shortcuts(&mut self, key: KeyEvent) -> bool {
        match key.code {
            // Enter search mode
            KeyCode::Char('/') => {
                self.search_count = self.get_count(); // consumes pending_count
                self.search_input.clear();
                self.mode = Mode::Search;
            }

            // Search next
            KeyCode::Char('n') => {
                let count = self.get_count();
                self.last_cmd = LastCmd::SearchNext(count);
                self.search_next(count);
            }

            // Search prev
            KeyCode::Char('N') => {
                let count = self.get_count();
                self.last_cmd = LastCmd::SearchPrev(count);
                self.search_prev(count);
            }

            // Jump to search origin
            KeyCode::Char('\'') => {
                self.pending_count = String::new();
                self.jump_to_search_origin();
            }

            _ => return false,
        }
        true
    }

    /// Handle miscellaneous keys (quit, help, repeat, editor, etc.).
    fn handle_misc_key(&mut self, key: KeyEvent) {
        match key.code {
            // Quit
            KeyCode::Char('q') | KeyCode::Char('Q') => {
                self.quit = true;
            }

            // Show position info
            KeyCode::Char('=') => {
                self.get_count();
                self.status_msg = Some(self.status_normal());
            }

            // Help
            KeyCode::Char('h') | KeyCode::Char('?') => {
                self.pending_count = String::new();
                self.status_msg = Some(
                    "SPACE/z:page-dn  b:page-up  d:half-dn  u:half-up  g:top  G:end  /:search  n:next  N:prev  q:quit  v:editor  ::command"
                        .to_string(),
                );
            }

            // Ctrl-L: redraw (no-op, frame redraws)
            KeyCode::Char('l') if key.modifiers.contains(KeyModifiers::CONTROL) => {}

            // Repeat last command
            KeyCode::Char('.') => {
                let cmd = self.last_cmd.clone();
                self.pending_count = String::new();
                match cmd {
                    LastCmd::None => {}
                    LastCmd::ScrollDown(n) => self.scroll_down(n),
                    LastCmd::ScrollUp(n) => self.scroll_up(n),
                    LastCmd::HalfDown => self.scroll_half_down(),
                    LastCmd::HalfUp => self.scroll_half_up(),
                    LastCmd::SearchNext(n) => self.search_next(n),
                    LastCmd::SearchPrev(n) => self.search_prev(n),
                }
            }

            // Enter command mode
            KeyCode::Char(':') => {
                self.pending_count = String::new();
                self.command_input.clear();
                self.mode = Mode::Command;
            }

            // Launch editor
            KeyCode::Char('v') => {
                self.pending_count = String::new();
                if self.secure_mode {
                    self.status_msg = Some("Editor disabled in secure mode".to_string());
                } else {
                    self.launch_editor();
                }
            }

            // Bare ! enters command mode pre-filled with !
            KeyCode::Char('!') => {
                if self.secure_mode {
                    self.pending_count = String::new();
                    self.status_msg = Some("Shell commands disabled in secure mode".to_string());
                } else {
                    self.pending_count = String::new();
                    self.command_input = "!".to_string();
                    self.mode = Mode::Command;
                }
            }

            // Invalid key in silent mode
            _ => {
                self.pending_count = String::new();
                if self.silent {
                    self.status_msg = Some("[Press SPACE to continue, 'q' to quit.]".to_string());
                }
            }
        }
    }

    fn handle_search_key(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Enter => {
                self.commit_search();
            }
            KeyCode::Esc => {
                self.mode = Mode::Normal;
                self.search_input.clear();
            }
            KeyCode::Backspace => {
                if self.search_input.is_empty() {
                    self.mode = Mode::Normal;
                } else {
                    self.search_input.pop();
                }
            }
            KeyCode::Char(c) => {
                self.handle_search_char(c);
            }
            _ => {}
        }
    }

    fn handle_command_key(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Esc => {
                self.mode = Mode::Normal;
                self.command_input.clear();
            }
            KeyCode::Backspace => {
                if self.command_input.is_empty() {
                    self.mode = Mode::Normal;
                } else {
                    self.command_input.pop();
                }
            }
            KeyCode::Enter => {
                let cmd = std::mem::take(&mut self.command_input);
                self.mode = Mode::Normal;
                self.dispatch_command(&cmd);
            }
            KeyCode::Char(c) => {
                self.command_input.push(c);
            }
            _ => {}
        }
    }

    fn dispatch_command(&mut self, cmd: &str) {
        let trimmed = cmd.trim();

        // Parse optional leading integer count (e.g. "2n" → count=2, rest="n")
        let digit_end = trimmed
            .find(|c: char| !c.is_ascii_digit())
            .unwrap_or(trimmed.len());
        let count: usize = if digit_end > 0 {
            trimmed[..digit_end].parse::<usize>().unwrap_or(1).max(1)
        } else {
            1
        };
        let rest = &trimmed[digit_end..];

        match rest {
            "n" => {
                self.next_file(count);
            }
            "p" => {
                self.prev_file(count);
            }
            "f" => {
                let msg = self.status_normal();
                self.status_msg = Some(msg);
            }
            "q" => {
                self.quit = true;
            }
            s if s.starts_with('!') => {
                if self.secure_mode {
                    self.status_msg = Some("Shell commands disabled in secure mode".to_string());
                    return;
                }
                let shell_cmd = &s[1..];
                if !shell_cmd.is_empty() {
                    self.run_shell(shell_cmd);
                } else {
                    self.status_msg = Some("No command given".to_string());
                }
            }
            "" => {}
            other => {
                self.status_msg = Some(format!("unknown command: {}", other));
            }
        }
    }

    fn launch_editor(&mut self) {
        let editor = std::env::var("VISUAL")
            .or_else(|_| std::env::var("EDITOR"))
            .unwrap_or_else(|_| "vi".to_string());

        let file = match &self.current_buffer().source {
            crate::buffer::Source::File(p) => p.display().to_string(),
            crate::buffer::Source::Stdin => {
                self.status_msg = Some("Cannot edit stdin buffer".to_string());
                return;
            }
        };

        let line_arg = format!("+{}", self.top_line + 1);

        let _ = crossterm::terminal::disable_raw_mode();
        let _ = crossterm::execute!(std::io::stdout(), crossterm::terminal::LeaveAlternateScreen);

        match std::process::Command::new(&editor)
            .arg(&line_arg)
            .arg(&file)
            .status()
        {
            Ok(status) if !status.success() => {
                self.status_msg = Some(format!("{} exited with {}", editor, status));
            }
            Err(e) => {
                self.status_msg = Some(format!("failed to launch {}: {}", editor, e));
            }
            _ => {}
        }

        let _ = crossterm::terminal::enable_raw_mode();
        let _ = crossterm::execute!(std::io::stdout(), crossterm::terminal::EnterAlternateScreen);
    }

    fn run_shell(&mut self, cmd: &str) {
        let _ = crossterm::terminal::disable_raw_mode();
        let _ = crossterm::execute!(std::io::stdout(), crossterm::terminal::LeaveAlternateScreen);

        let _ = std::process::Command::new("sh").arg("-c").arg(cmd).status();

        let _ = crossterm::terminal::enable_raw_mode();
        let _ = crossterm::execute!(std::io::stdout(), crossterm::terminal::EnterAlternateScreen);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::buffer::{Buffer, Source};
    use crate::cli::Cli;
    use clap::Parser;

    fn make_app(line_count: usize) -> App {
        let lines: Vec<String> = (0..line_count).map(|i| format!("line {}", i)).collect();
        let buf = Buffer {
            lines,
            source: Source::Stdin,
        };
        let cli = Cli::parse_from(["morex"]);
        let mut app = App::new(vec![buf], &cli);
        app.viewport_height = 10;
        app.viewport_width = 80;
        app
    }

    #[test]
    fn test_scroll_down_clamps() {
        let mut app = make_app(15);
        // max_top = 15 - 10 = 5
        app.scroll_down(100);
        assert_eq!(app.top_line, 5);
    }

    #[test]
    fn test_scroll_up_clamps() {
        let mut app = make_app(20);
        app.top_line = 3;
        app.scroll_up(100);
        assert_eq!(app.top_line, 0);
    }

    #[test]
    fn test_scroll_down_normal() {
        let mut app = make_app(30);
        app.scroll_down(5);
        assert_eq!(app.top_line, 5);
    }

    #[test]
    fn test_scroll_half_down() {
        let mut app = make_app(40);
        app.scroll_half_down(); // half of 10 = 5
        assert_eq!(app.top_line, 5);
    }

    #[test]
    fn test_jump_to_line_clamps() {
        let mut app = make_app(15);
        app.jump_to_line(1000);
        assert_eq!(app.top_line, 5); // max_top = 5
    }

    #[test]
    fn test_jump_to_line_zero() {
        let mut app = make_app(20);
        app.top_line = 5;
        app.jump_to_line(0);
        assert_eq!(app.top_line, 0);
    }

    #[test]
    fn test_get_count_empty() {
        let mut app = make_app(10);
        assert_eq!(app.get_count(), 1);
    }

    #[test]
    fn test_get_count_value() {
        let mut app = make_app(10);
        app.pending_count = "42".to_string();
        assert_eq!(app.get_count(), 42);
        assert!(app.pending_count.is_empty());
    }

    #[test]
    fn test_get_count_invalid() {
        let mut app = make_app(10);
        app.pending_count = "abc".to_string();
        assert_eq!(app.get_count(), 1);
    }

    #[test]
    fn test_at_eof_small_content() {
        let app = make_app(5); // 5 lines, viewport 10 → always at EOF
        assert!(app.at_eof());
    }

    #[test]
    fn test_at_eof_large_content() {
        let app = make_app(100);
        assert!(!app.at_eof());
    }

    #[test]
    fn test_next_file_clamped() {
        let buf1 = Buffer {
            lines: vec!["a".to_string()],
            source: Source::Stdin,
        };
        let buf2 = Buffer {
            lines: vec!["b".to_string()],
            source: Source::Stdin,
        };
        let cli = Cli::parse_from(["morex"]);
        let mut app = App::new(vec![buf1, buf2], &cli);
        app.next_file(100); // should clamp to last
        assert_eq!(app.file_idx, 1);
    }

    #[test]
    fn test_prev_file_clamped() {
        let cli = Cli::parse_from(["morex"]);
        let buf = Buffer {
            lines: vec![],
            source: Source::Stdin,
        };
        let mut app = App::new(vec![buf], &cli);
        app.prev_file(100);
        assert_eq!(app.file_idx, 0);
    }

    #[test]
    fn test_markdown_cache_cleared_on_next_file() {
        let cli = Cli::parse_from(["morex"]);
        let buf1 = Buffer {
            lines: vec!["# Hello".to_string(), "world".to_string()],
            source: Source::Stdin,
        };
        let buf2 = Buffer {
            lines: vec!["# Second".to_string(), "file".to_string()],
            source: Source::Stdin,
        };
        let mut app = App::new(vec![buf1, buf2], &cli);
        app.viewport_height = 10;
        app.viewport_width = 80;
        app.is_markdown = true;
        app.ensure_markdown_rendered();
        assert!(app.markdown_cache.is_some());
        app.next_file(1);
        assert!(app.markdown_cache.is_none());
    }

    #[test]
    fn test_markdown_cache_cleared_on_prev_file() {
        let cli = Cli::parse_from(["morex"]);
        let buf1 = Buffer {
            lines: vec!["# First".to_string()],
            source: Source::Stdin,
        };
        let buf2 = Buffer {
            lines: vec!["# Second".to_string()],
            source: Source::Stdin,
        };
        let mut app = App::new(vec![buf1, buf2], &cli);
        app.viewport_height = 10;
        app.viewport_width = 80;
        app.is_markdown = true;
        app.file_idx = 1;
        app.ensure_markdown_rendered();
        assert!(app.markdown_cache.is_some());
        app.prev_file(1);
        assert!(app.markdown_cache.is_none());
    }

    // -- T-65: Large file markdown cache tests --------------------------------

    #[test]
    fn test_large_file_cache_renders_only_window() {
        // Create app with > 1000 lines at top_line=0
        let mut app = make_app(1200);
        app.is_markdown = true;
        app.top_line = 0;
        app.ensure_markdown_rendered();
        // cache_start should be 0 (saturating_sub(50) at top=0)
        assert_eq!(app.markdown_cache_start, 0);
        // cache should only cover a window, not all 1200 lines
        // window = start..end where end = (0 + 10 + 50).min(1200) = 60
        let cache_len = app.markdown_cache.as_ref().unwrap().len();
        assert!(
            cache_len < 1200,
            "large file cache should not render all lines, got {}",
            cache_len
        );
    }

    #[test]
    fn test_large_file_cache_invalidated_on_scroll() {
        // Create app with > 1000 lines, render at top_line=0, then scroll to 600
        let mut app = make_app(1200);
        app.is_markdown = true;
        app.top_line = 0;
        app.ensure_markdown_rendered();
        // Initial cache_start should be 0
        assert_eq!(app.markdown_cache_start, 0);

        // Scroll far outside the initial window (0..60)
        app.top_line = 600;
        app.ensure_markdown_rendered();
        // Cache should have been re-rendered with new start
        // new start = 600.saturating_sub(50) = 550
        assert_eq!(app.markdown_cache_start, 550);
    }

    #[test]
    fn test_small_file_cache_covers_all() {
        // Create app with 10 lines (well below 1000 threshold)
        let mut app = make_app(10);
        app.is_markdown = true;
        app.top_line = 0;
        app.ensure_markdown_rendered();
        // Small file: cache_start must be 0 (full file rendered from line 0)
        assert_eq!(app.markdown_cache_start, 0);
        assert!(app.markdown_cache.is_some());
        let cache_len = app.markdown_cache.as_ref().unwrap().len();
        // The 10 input lines have no blank-line separators so the markdown
        // renderer merges them into one paragraph — cache_len < 10 is expected.
        // The key invariants are: cache_start == 0 (asserted above) and the
        // entire file was rendered (cache is non-empty).
        assert!(cache_len > 0, "small file cache should not be empty");
    }

    #[test]
    fn test_large_file_cache_start_tracks_top_line() {
        // Create app with > 1000 lines, set top_line=200, render
        let mut app = make_app(1200);
        app.is_markdown = true;
        app.top_line = 200;
        app.ensure_markdown_rendered();
        // cache_start should be top_line.saturating_sub(50) = 150
        assert_eq!(app.markdown_cache_start, 150);
    }

    // -- T-68: Search error path tests ----------------------------------------

    #[test]
    fn test_commit_search_invalid_regex() {
        let mut app = make_app(10);
        app.search_input = "[invalid[regex".to_string();
        app.commit_search();
        // status_msg should contain an error indication
        let msg = app.status_msg.as_deref().unwrap_or("");
        let msg_lower = msg.to_lowercase();
        assert!(
            msg_lower.contains("regex")
                || msg_lower.contains("invalid")
                || msg_lower.contains("error"),
            "expected regex error message, got: {:?}",
            msg
        );
        // Mode should have been reset to Normal
        assert_eq!(app.mode, Mode::Normal);
    }

    #[test]
    fn test_commit_search_pattern_not_found() {
        let mut app = make_app(10);
        // Lines are "line 0", "line 1", ... none contain "ZZZZZNOTHERE"
        app.search_input = "ZZZZZNOTHERE".to_string();
        app.commit_search();
        let msg = app.status_msg.as_deref().unwrap_or("");
        assert!(
            msg.contains("ZZZZZNOTHERE") || msg.to_lowercase().contains("not found"),
            "expected not-found message, got: {:?}",
            msg
        );
    }

    #[test]
    fn test_commit_search_empty_pattern() {
        let mut app = make_app(10);
        app.search_input = String::new();
        // Should not panic; either clears search or shows a message
        app.commit_search();
        // Mode must return to Normal regardless
        assert_eq!(app.mode, Mode::Normal);
        // top_line should not have changed (no pattern to jump to)
        assert_eq!(app.top_line, 0);
    }

    // -- T-69: Digit count accumulation tests ---------------------------------

    #[test]
    fn test_get_count_single_digit() {
        let mut app = make_app(10);
        app.pending_count = "5".to_string();
        assert_eq!(app.get_count(), 5);
        assert!(
            app.pending_count.is_empty(),
            "pending_count should be cleared after get_count"
        );
    }

    #[test]
    fn test_get_count_multi_digit() {
        let mut app = make_app(10);
        app.pending_count = "42".to_string();
        assert_eq!(app.get_count(), 42);
        assert!(app.pending_count.is_empty());
    }

    #[test]
    fn test_get_count_empty_defaults_to_one() {
        let mut app = make_app(10);
        app.pending_count = String::new();
        assert_eq!(app.get_count(), 1);
    }

    #[test]
    fn test_get_count_non_numeric_defaults_to_one() {
        let mut app = make_app(10);
        app.pending_count = "abc".to_string();
        assert_eq!(app.get_count(), 1);
        assert!(app.pending_count.is_empty());
    }

    // -- T-82: pipe backward scroll blocked -----------------------------------

    #[test]
    fn test_pipe_backward_scroll_blocked() {
        let mut app = make_app(100);
        app.top_line = 20;
        app.is_pipe = true;

        // 'b' should be blocked
        let key_b = KeyEvent::new(KeyCode::Char('b'), KeyModifiers::NONE);
        app.handle_key(key_b);
        assert_eq!(app.top_line, 20, "top_line must not change for 'b' on pipe");
        assert!(
            app.status_msg
                .as_deref()
                .unwrap_or("")
                .contains("Cannot scroll backward"),
            "expected pipe error message for 'b'"
        );

        // 'u' should also be blocked
        app.status_msg = None;
        let key_u = KeyEvent::new(KeyCode::Char('u'), KeyModifiers::NONE);
        app.handle_key(key_u);
        assert_eq!(app.top_line, 20, "top_line must not change for 'u' on pipe");
        assert!(
            app.status_msg
                .as_deref()
                .unwrap_or("")
                .contains("Cannot scroll backward"),
            "expected pipe error message for 'u'"
        );
    }

    // -- T-84: secure mode blocks shell ---------------------------------------

    #[test]
    fn test_secure_mode_blocks_shell() {
        let mut app = make_app(10);
        app.secure_mode = true;

        // dispatch_command with !cmd should be blocked
        app.dispatch_command("!echo hello");
        assert!(
            app.status_msg
                .as_deref()
                .unwrap_or("")
                .contains("secure mode"),
            "expected secure mode message for shell command"
        );
    }

    // -- T-85: count prefix for :n/:p -----------------------------------------

    #[test]
    fn test_dispatch_command_count_n() {
        let cli = Cli::parse_from(["morex"]);
        let bufs: Vec<Buffer> = (0..5)
            .map(|i| Buffer {
                lines: vec![format!("file {}", i)],
                source: Source::Stdin,
            })
            .collect();
        let mut app = App::new(bufs, &cli);
        app.viewport_height = 10;
        app.dispatch_command("2n");
        assert_eq!(app.file_idx, 2, ":2n should advance 2 files");
    }

    #[test]
    fn test_dispatch_command_count_p() {
        let cli = Cli::parse_from(["morex"]);
        let bufs: Vec<Buffer> = (0..5)
            .map(|i| Buffer {
                lines: vec![format!("file {}", i)],
                source: Source::Stdin,
            })
            .collect();
        let mut app = App::new(bufs, &cli);
        app.viewport_height = 10;
        app.file_idx = 4;
        app.dispatch_command("3p");
        assert_eq!(app.file_idx, 1, ":3p should go back 3 files");
    }

    // -- T-86: count prefix for /pattern --------------------------------------

    #[test]
    fn test_search_count_jumps_to_nth() {
        let _app = make_app(0);
        // Build a buffer with lines where "match" appears at lines 0, 5, 10
        let lines: Vec<String> = (0..20)
            .map(|i| {
                if i % 5 == 0 {
                    "match".to_string()
                } else {
                    "other".to_string()
                }
            })
            .collect();
        let buf = Buffer {
            lines,
            source: Source::Stdin,
        };
        let cli = Cli::parse_from(["morex"]);
        let mut app2 = App::new(vec![buf], &cli);
        app2.viewport_height = 1;
        app2.viewport_width = 80;

        // Search for 3rd match (lines 0, 5, 10 → should land on 10)
        app2.search_count = 3;
        app2.search_input = "match".to_string();
        app2.commit_search();
        assert_eq!(
            app2.top_line, 10,
            "3rd match should be at line 10, got {}",
            app2.top_line
        );
        // search_count should be reset to 1
        assert_eq!(app2.search_count, 1);
    }

    // -- T-91: z with count resizes viewport ----------------------------------

    #[test]
    fn test_z_with_count_resizes_viewport() {
        let mut app = make_app(100);
        app.viewport_height = 10;
        // Set count prefix to 20, then press 'z'
        app.pending_count = "20".to_string();
        let key_z = KeyEvent::new(KeyCode::Char('z'), KeyModifiers::NONE);
        app.handle_key(key_z);
        assert_eq!(
            app.viewport_height, 20,
            "z with count 20 should resize viewport to 20"
        );
    }

    // -- T-93: Ctrl-C quits ---------------------------------------------------

    #[test]
    fn test_ctrl_c_quits() {
        let mut app = make_app(10);
        assert!(!app.quit);
        let key = KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL);
        app.handle_key(key);
        assert!(app.quit, "Ctrl-C should set quit=true");
    }
}
