# morex — Requirements

## Overview

`morex` is a fast, feature-rich Linux pager written in Rust.
It is a superset of the classic `more` command, adding vi-style search and rich Markdown rendering.
Performance is a hard requirement: every keypress and render must complete in milliseconds.

---

## 1. Core Pager — Full `more` Compatibility

### 1.1 CLI Invocation

| Syntax | Description |
|---|---|
| `morex [options] [+/pattern] [+linenum] <file> [file...]` | View one or more files |
| `command \| morex` | Read from stdin (pipe mode) |

### 1.2 CLI Options

| Flag | Description |
|---|---|
| `-d` / `--silent` | Show friendly prompts instead of beeping on invalid key |
| `-l` / `--logical` | Do not pause on form-feed (`^L`) characters |
| `-e` / `--exit-on-eof` | Exit automatically at end of file |
| `-f` / `--no-pause` | Count logical lines, not screen lines (don't fold long lines) |
| `-p` / `--print-over` | Clear screen before each page instead of scrolling |
| `-c` / `--clean-print` | Paint each screen from top, clearing remainder of each line |
| `-s` / `--squeeze-blank` | Collapse multiple consecutive blank lines into one |
| `-n <num>` / `--lines <num>` | Set number of lines per screen |
| `+/pattern` | Start at first occurrence of pattern |
| `+<linenum>` | Start at specified line number |

### 1.3 Interactive Keybindings

All keybindings are vi-inspired, matching `more` exactly.
Commands may be preceded by a count `k`.

| Key | Action |
|---|---|
| `SPACE` | Scroll forward one screen (or `k` lines) |
| `ENTER` / `RETURN` | Scroll forward one line (or `k` lines) |
| `z` | Scroll forward one screen; sets new default screen size if `k` given |
| `d` / `CTRL-D` | Scroll forward half screen (11 lines default); `k` sets new default |
| `b` / `CTRL-B` | Scroll backward one screen (or `k` screens); files only, not pipes |
| `f` | Skip forward `k` screenfuls |
| `s` | Skip forward `k` lines |
| `q` / `Q` / `INTERRUPT` | Quit |
| `h` / `?` | Show help / keybinding summary |
| `=` | Show current line number |
| `'` (apostrophe) | Jump to position where last search started |
| `^L` | Redraw / refresh screen |
| `.` | Repeat last command |
| `v` | Open current position in `$VISUAL` or `$EDITOR` (falls back to `vi`) |
| `!cmd` / `:!cmd` | Execute shell command |
| `:n` | Go to next file (or `k`th next file) |
| `:p` | Go to previous file (or `k`th previous file) |
| `:f` | Display current file name and line number |

### 1.4 Multiple File Support

- Accept multiple file arguments
- Navigate between files with `:n` (next) and `:p` (previous)
- Status bar shows current file name, current line, and total lines
- Wrap-around between files is not performed (stop at last/first file)

### 1.5 Pipe / Stdin Support

- When input is a pipe, backward scrolling (`b`) is disabled
- Buffer stdin into memory as it streams in

### 1.6 Environment Variables

| Variable | Effect |
|---|---|
| `MORE` | Default options (prepended to CLI args) |
| `TERM` | Terminal type for capability detection |
| `VISUAL` / `EDITOR` | Editor launched by `v` key |
| `POSIXLY_CORRECT` | Disables exit-on-eof |
| `MORESECURE` / `PAGERSECURE` | Secure mode: disables `!cmd` and `v` |

---

## 2. Search

### 2.1 Vi-Style Search

| Key | Action |
|---|---|
| `/pattern` | Enter search mode; search forward for pattern |
| `n` | Jump to next occurrence of last pattern |
| `N` | Jump to previous occurrence of last pattern |
| `'` | Return to position where last search started |

### 2.2 Search Behavior

- Typing `/` activates a search prompt at the bottom of the screen
- Pattern is a regular expression (same as `more`/POSIX ERE)
- All matches on visible lines are highlighted
- Search wraps around the file (with visual indication)
- Count prefix supported: `3/pattern` jumps to 3rd occurrence
- Search state persists across file navigation

---

## 3. Markdown Rendering

### 3.1 Detection

- Activated automatically when the file extension is `.md` or `.markdown`
- Can be forced with `--markdown` / `-m` flag
- Can be disabled with `--no-markdown` flag

### 3.2 Rendering Features

| Element | Rendering |
|---|---|
| `# H1` | Bold, large, colored (distinct accent color) |
| `## H2` | Bold, colored (slightly smaller accent) |
| `### H3–H6` | Bold, progressively dimmer accent |
| `**bold**` | Bold text |
| `*italic*` | Italic text |
| `~~strikethrough~~` | Strikethrough text |
| `` `inline code` `` | Highlighted background, monospace color |
| ` ```code block``` ` | Syntax-highlighted block with border |
| `> blockquote` | Indented with colored left border |
| `- / * / 1. lists` | Rendered with bullet/number prefix |
| `[text](url)` | Colored link text (URL shown on status bar on hover if supported) |
| `---` | Horizontal rule rendered as a line |
| Tables | Aligned columns with border characters |

### 3.3 Syntax Highlighting in Code Blocks

- Language detected from fenced code block tag (e.g., ` ```rust `)
- Syntax highlighted using token colors

---

## 4. Status Bar

- Always visible at the bottom of the screen
- Shows: `filename  line X/Y  (P%)`
- In search mode: shows search prompt `/pattern`
- In multi-file mode: shows `[file 2/5] filename`
- In pipe mode: shows `(stdin)`

---

## 5. Performance Requirements

- **Render latency**: every keypress must produce a visible update in < 16 ms (60 fps equivalent)
- **Startup time**: first byte displayed in < 50 ms for files up to 1 GB
- **Memory**: lazy/streaming load; do not read entire file into memory at startup
- **Large file support**: files of any size must be navigable without degradation
- No blocking I/O on the render thread

---

## 6. Technology Stack

| Concern | Library |
|---|---|
| TUI / rendering | [`ratatui`](https://github.com/ratatui/ratatui) |
| Terminal backend | [`crossterm`](https://github.com/crossterm-rs/crossterm) |
| Markdown parsing | [`comrak`](https://github.com/kivikakk/comrak) (CommonMark + GFM) |
| Markdown terminal styling | [`termimad`](https://github.com/Canop/termimad) |
| Regex search | [`regex`](https://github.com/rust-lang/regex) |
| CLI argument parsing | [`clap`](https://github.com/clap-rs/clap) |
| Syntax highlighting | [`syntect`](https://github.com/trishume/syntect) |

---

## 7. Quality Requirements

- All public APIs documented with `///` doc comments
- Every module has unit tests (`#[cfg(test)]`)
- All user inputs validated at boundaries — never panic on bad input
- `cargo fmt`, `cargo clippy`, and `cargo test` must pass on every commit
- External QA test suite (Go) covers all features and corner cases
- Performance benchmarks enforced: regressions are treated as bugs

---

## 8. Out of Scope (v1)

- Mouse support
- Config file (theme customization)
- Plugin system
- Windows support (Linux only for v1)
