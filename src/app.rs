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

    /// Return the lines to display: rendered markdown when applicable, or
    /// the raw buffer lines converted to `Line<'static>`.
    #[allow(dead_code)]
    pub fn rendered_lines(&mut self) -> &[Line<'static>] {
        self.ensure_markdown_rendered();
        if self.is_markdown {
            if let Some(ref cache) = self.markdown_cache {
                return cache.as_slice();
            }
        }
        // Fallback: raw lines — we store them in the cache for a uniform interface
        if self.markdown_cache.is_none() {
            let lines: Vec<Line<'static>> = self
                .current_buffer()
                .lines
                .iter()
                .map(|l| Line::raw(l.clone()))
                .collect();
            self.markdown_cache = Some(lines);
        }
        self.markdown_cache.as_deref().unwrap_or(&[])
    }

    pub fn current_buffer(&self) -> &Buffer {
        &self.buffers[self.file_idx]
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
                } else if !pat.is_empty() {
                    self.status_msg = Some(format!("Pattern not found: {}", pat));
                }
            }
            Err(e) => {
                self.status_msg = Some(format!("Invalid regex: {}", e));
            }
        }
        self.mode = Mode::Normal;
    }

    pub fn search_next(&mut self, n: usize) {
        for _ in 0..n {
            if let Some(line) = self.search.next() {
                self.jump_to_line(line);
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

        match key.code {
            // Quit
            KeyCode::Char('q') | KeyCode::Char('Q') => {
                self.quit = true;
            }

            // Scroll down one page
            KeyCode::Char(' ') | KeyCode::Char('z') => {
                let count = self.get_count();
                let n = count * self.viewport_height;
                self.last_cmd = LastCmd::ScrollDown(n);
                self.scroll_down(n);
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

            // Scroll up one page
            KeyCode::Char('b') => {
                let count = self.get_count();
                let n = count * self.viewport_height;
                self.last_cmd = LastCmd::ScrollUp(n);
                self.scroll_up(n);
            }

            // Ctrl-B: scroll up one page
            KeyCode::Char('u') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                self.last_cmd = LastCmd::HalfUp;
                self.scroll_half_up();
            }

            // Half page up
            KeyCode::Char('u') => {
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

            // Jump to search origin
            KeyCode::Char('\'') => {
                self.pending_count = String::new();
                self.jump_to_search_origin();
            }

            // Enter search mode
            KeyCode::Char('/') => {
                self.pending_count = String::new();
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

            // Enter command mode
            KeyCode::Char(':') => {
                self.pending_count = String::new();
                self.command_input.clear();
                self.mode = Mode::Command;
            }

            // Launch editor
            KeyCode::Char('v') => {
                self.pending_count = String::new();
                self.launch_editor();
            }

            // Shell command hint
            KeyCode::Char('!') => {
                self.pending_count = String::new();
                self.status_msg = Some("use :!cmd to run shell commands".to_string());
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
        match trimmed {
            "n" => {
                self.next_file(1);
            }
            "p" => {
                self.prev_file(1);
            }
            "f" => {
                let msg = self.status_normal();
                self.status_msg = Some(msg);
            }
            "q" => {
                self.quit = true;
            }
            s if s.starts_with('!') => {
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

        let _ = std::process::Command::new(&editor)
            .arg(&line_arg)
            .arg(&file)
            .status();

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
}
