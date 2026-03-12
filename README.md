# morex

A fast, feature-rich Linux pager written in Rust — a drop-in superset of `more` with vi-style search and rich Markdown rendering.

```
morex [options] [+/pattern] [+linenum] <file> [file...]
command | morex
```

---

## Why morex?

| | `more` | `less` | `bat` | **morex** |
|---|---|---|---|---|
| `more`-compatible keybindings | ✅ | partial | ❌ | ✅ |
| Vi-style regex search | ❌ | ✅ | ❌ | ✅ |
| Markdown rendering | ❌ | ❌ | partial | ✅ full |
| Syntax highlighting | ❌ | ❌ | ✅ | ✅ |
| Task list checkboxes | ❌ | ❌ | ❌ | ✅ |
| Table alignment | ❌ | ❌ | ❌ | ✅ |
| Word wrap to viewport | ❌ | ❌ | ❌ | ✅ |
| Startup < 50 ms | ✅ | ✅ | ✅ | ✅ |

---

## Installation

### From source

```bash
cargo install --path .
```

Requires Rust 1.70+ (stable).

### Dependencies

No runtime dependencies. All rendering (Markdown, syntax highlighting) is statically linked.

---

## Quick Start

```bash
# View a file
morex file.txt

# View a Markdown file (auto-detected by extension)
morex README.md

# Force Markdown rendering on any file
morex -m somefile

# Pipe content
git log | morex

# Start at a line or pattern
morex +42 file.txt
morex +/TODO file.txt

# View multiple files
morex *.md
```

---

## CLI Options

| Flag | Long form | Description |
|------|-----------|-------------|
| `-d` | `--silent` | Friendly prompts instead of beeping on invalid key |
| `-l` | `--logical` | Do not pause on form-feed (`^L`) characters |
| `-e` | `--exit-on-eof` | Exit automatically at end of file |
| `-f` | `--no-pause` | Auto-advance to next file at EOF (don't pause) |
| `-p` | `--print-over` | Skip alternate screen (render inline) |
| `-c` | `--clean-print` | Clear screen before each page draw |
| `-s` | `--squeeze-blank` | Collapse consecutive blank lines into one |
| `-n NUM` | `--lines NUM` | Set number of lines per screen |
| `-m` | `--markdown` | Force Markdown rendering |
| | `--no-markdown` | Disable Markdown rendering for `.md` files |

---

## Keybindings

All commands may be preceded by a count `N`.

### Navigation

| Key | Action |
|-----|--------|
| `SPACE` | Scroll forward one screen |
| `ENTER` | Scroll forward one line (`N` lines with count) |
| `z` | Scroll forward one screen; `Nz` sets new screen size |
| `d` / `Ctrl-D` | Scroll forward half screen |
| `b` | Scroll backward one screen (files only, not pipes) |
| `u` | Scroll backward half screen (files only) |
| `f` | Skip forward `N` screenfuls |
| `s` | Skip forward `N` lines |
| `g` / `<` | Jump to beginning |
| `G` / `>` | Jump to end |
| `.` | Repeat last command |

### Search

| Key | Action |
|-----|--------|
| `/pattern` | Search forward for regex pattern |
| `N/pattern` | Jump to `N`th occurrence |
| `n` | Next occurrence |
| `N` | Previous occurrence |
| `'` | Return to position where last search started |

### Multi-file

| Key | Action |
|-----|--------|
| `:n` | Next file (`N:n` skips N files) |
| `:p` | Previous file (`N:p` goes back N files) |
| `:f` | Show current filename and line |

### Miscellaneous

| Key | Action |
|-----|--------|
| `q` / `Q` / `Ctrl-C` | Quit |
| `h` / `?` | Show keybinding help |
| `=` | Show current position info |
| `^L` | Redraw screen |
| `v` | Open in `$VISUAL` / `$EDITOR` (falls back to `vi`) |
| `!cmd` / `:!cmd` | Execute shell command |

---

## Markdown Rendering

Activated automatically for `.md` and `.markdown` files. Override with `-m` (force) or `--no-markdown` (disable).

| Element | Rendering |
|---------|-----------|
| `# H1` – `###### H6` | Colored prefixes, distinct per level |
| `**bold**` | Bold |
| `*italic*` | Italic |
| `~~strikethrough~~` | Strikethrough |
| `` `inline code` `` | Yellow on dark background |
| ` ```lang ``` ` | Syntax-highlighted block (via syntect) |
| `> blockquote` | `│` bar prefix |
| `- / * / 1.` lists | Bullet (`•`) or numbered prefix |
| `  - nested` | Indented sub-lists |
| `- [ ] / - [x]` | Task list checkboxes `☐` / `☑` |
| `[text](url)` | Blue underlined link |
| `---` | Full-width horizontal rule |
| Tables | Column-aligned with `├─┼─┤` header separator |
| Paragraphs | Word-wrapped to terminal width |
| `^super^` | Superscript |

**Syntax highlighting** in fenced code blocks uses [syntect](https://github.com/trishume/syntect) with the `base16-ocean.dark` theme. Supported languages include Rust, Python, JavaScript, Go, C/C++, Shell, SQL, and [many more](https://github.com/sublimehq/Packages).

---

## Environment Variables

| Variable | Effect |
|----------|--------|
| `MORE` | Default options (prepended to CLI args) |
| `VISUAL` / `EDITOR` | Editor launched by `v` key |
| `POSIXLY_CORRECT` | Disables exit-on-eof (POSIX strict mode) |
| `MORESECURE` / `PAGERSECURE` | Secure mode: disables `!cmd` shell and `v` editor |

---

## Performance

Benchmarked on AMD Ryzen 9 5900X:

| File size | Startup | Notes |
|-----------|---------|-------|
| 100 lines | ~1.3 ms | |
| 10 000 lines | ~4 ms | |
| 100 000 lines | ~27 ms | Markdown lazy-renders visible window only |

Large file support: files over 1 000 lines use windowed Markdown rendering — only the visible portion (plus 50-line padding) is rendered at a time. Cache is invalidated on scroll.

---

## Comparison with Other Pagers

### vs `more`

morex is a strict superset. Every `more` flag and keybinding works identically. morex adds vi-style regex search, Markdown rendering, syntax highlighting, and extended navigation (count prefixes, `Ctrl-C`, etc.).

### vs `less`

`less` has more scroll features (mouse, horizontal scroll) but no Markdown rendering. morex uses `more`-compatible keybindings rather than `less`-style.

### vs `bat`

`bat` is a syntax-highlighted `cat`, not a pager — it dumps to stdout and exits. morex is an interactive pager with search, navigation, and full Markdown support.

### vs `glow`

`glow` is a dedicated Markdown viewer with beautiful output. morex covers ~90% of glow's rendering for everyday GitHub READMEs, while also functioning as a full pager for any file type.

---

## Technology Stack

| Concern | Crate |
|---------|-------|
| TUI / rendering | [ratatui](https://github.com/ratatui/ratatui) |
| Terminal backend | [crossterm](https://github.com/crossterm-rs/crossterm) |
| Markdown parsing | [comrak](https://github.com/kivikakk/comrak) (CommonMark + GFM) |
| Syntax highlighting | [syntect](https://github.com/trishume/syntect) |
| Regex search | [regex](https://github.com/rust-lang/regex) |
| CLI parsing | [clap](https://github.com/clap-rs/clap) |
| Unicode display width | [unicode-width](https://github.com/unicode-rs/unicode-width) |

---

## License

MIT
