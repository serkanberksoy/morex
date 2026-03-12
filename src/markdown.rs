/// Markdown rendering for morex.
///
/// Parses the buffer lines as CommonMark using `comrak`, walks the AST, and
/// produces `ratatui::text::Line` values ready for display.  Fenced code
/// blocks are syntax-highlighted via `syntect`.
use comrak::nodes::{AstNode, ListType, NodeValue};
use comrak::{Arena, Options};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use std::sync::OnceLock;
use syntect::easy::HighlightLines;
use syntect::highlighting::{Theme, ThemeSet};
use syntect::parsing::SyntaxSet;
use syntect::util::LinesWithEndings;
use unicode_width::UnicodeWidthStr;

static SYNTAX_SET: OnceLock<SyntaxSet> = OnceLock::new();
static THEME_SET: OnceLock<ThemeSet> = OnceLock::new();
static THEME: OnceLock<Theme> = OnceLock::new();

// ---------------------------------------------------------------------------
// Accent colours (shared between renderer and tests)
// ---------------------------------------------------------------------------

pub(crate) const H1_COLOR: Color = Color::Cyan;
pub(crate) const H2_COLOR: Color = Color::Blue;
pub(crate) const H3_COLOR: Color = Color::LightBlue;
pub(crate) const H4_COLOR: Color = Color::Gray;
pub(crate) const H5_COLOR: Color = Color::DarkGray;
pub(crate) const H6_COLOR: Color = Color::DarkGray;
pub(crate) const LINK_COLOR: Color = Color::Blue;
pub(crate) const BLOCKQUOTE_COLOR: Color = Color::DarkGray;
pub(crate) const CODE_FG: Color = Color::Yellow;
pub(crate) const CODE_BG: Color = Color::DarkGray;

// ---------------------------------------------------------------------------
// Public entry point
// ---------------------------------------------------------------------------

/// Render `lines` as Markdown and return styled `Line` objects.
///
/// `viewport_width` is used when sizing horizontal rules and code-block
/// borders.
pub fn render(lines: &[String], viewport_width: usize) -> Vec<Line<'static>> {
    if lines.is_empty() {
        return Vec::new();
    }

    let src = lines.join("\n");

    let arena = Arena::new();
    let mut opts = Options::default();
    opts.extension.strikethrough = true;
    opts.extension.table = true;
    opts.extension.autolink = true;
    opts.extension.tasklist = true;
    opts.extension.superscript = true;

    let root = comrak::parse_document(&arena, &src, &opts);

    // Syntect resources — loaded once via OnceLock (data is embedded).
    let ss = SYNTAX_SET.get_or_init(SyntaxSet::load_defaults_newlines);
    let theme = THEME.get_or_init(|| {
        let ts = THEME_SET.get_or_init(ThemeSet::load_defaults);
        ts.themes
            .get("base16-ocean.dark")
            .or_else(|| ts.themes.values().next())
            .cloned()
            .unwrap_or_default()
    });

    let mut out: Vec<Line<'static>> = Vec::new();
    let ctx = Context::default();
    let rctx = RenderCtx {
        ss,
        theme,
        viewport_width,
    };
    render_node(root, &ctx, &mut out, &rctx);
    out
}

// ---------------------------------------------------------------------------
// Context flags carried through AST recursion
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Default)]
struct Context {
    bold: bool,
    italic: bool,
    strikethrough: bool,
    blockquote: bool,
    list_depth: usize,
}

// ---------------------------------------------------------------------------
// Rendering context: syntect resources + viewport width
// ---------------------------------------------------------------------------

struct RenderCtx<'a> {
    ss: &'a SyntaxSet,
    theme: &'a Theme,
    viewport_width: usize,
}

// ---------------------------------------------------------------------------
// Recursive AST walker
// ---------------------------------------------------------------------------

fn render_node<'a>(
    node: &'a AstNode<'a>,
    ctx: &Context,
    out: &mut Vec<Line<'static>>,
    rctx: &RenderCtx<'_>,
) {
    let data = node.data.borrow();
    let value = &data.value;

    match value {
        // -- Document root --------------------------------------------------
        NodeValue::Document => {
            drop(data);
            for child in node.children() {
                render_node(child, ctx, out, rctx);
            }
        }

        // -- Block quote ----------------------------------------------------
        NodeValue::BlockQuote => {
            drop(data);
            let mut inner: Vec<Line<'static>> = Vec::new();
            let child_ctx = Context {
                blockquote: true,
                ..ctx.clone()
            };
            for child in node.children() {
                render_node(child, &child_ctx, &mut inner, rctx);
            }
            let bar_style = Style::default().fg(BLOCKQUOTE_COLOR);
            for line in inner {
                let mut spans: Vec<Span<'static>> = vec![Span::styled("│ ".to_string(), bar_style)];
                spans.extend(line.spans);
                out.push(Line::from(spans));
            }
        }

        // -- List -----------------------------------------------------------
        NodeValue::List(list) => {
            let list_type = list.list_type;
            drop(data);
            let child_ctx = Context {
                list_depth: ctx.list_depth + 1,
                ..ctx.clone()
            };
            let mut item_num = 1u32;
            for child in node.children() {
                render_list_item(child, &child_ctx, out, list_type, item_num, rctx);
                item_num += 1;
            }
        }

        NodeValue::Item(_) | NodeValue::TaskItem(_) => {
            // Items are handled by the List branch above; fall through to
            // children if we ever land here directly.
            drop(data);
            for child in node.children() {
                render_node(child, ctx, out, rctx);
            }
        }

        // -- Headings -------------------------------------------------------
        NodeValue::Heading(heading) => {
            let level = heading.level;
            drop(data);

            let (prefix, style) = heading_style(level);
            let mut spans: Vec<Span<'static>> = vec![Span::styled(prefix, style)];
            for child in node.children() {
                collect_inline(child, ctx, style, out, &mut spans);
            }
            out.push(Line::from(spans));
        }

        // -- Paragraph ------------------------------------------------------
        NodeValue::Paragraph => {
            drop(data);
            let mut spans: Vec<Span<'static>> = Vec::new();
            for child in node.children() {
                collect_inline(child, ctx, Style::default(), out, &mut spans);
            }
            if !spans.is_empty() {
                out.extend(wrap_spans(spans, rctx.viewport_width));
            }
        }

        // -- Code block (fenced or indented) --------------------------------
        NodeValue::CodeBlock(cb) => {
            let fenced = cb.fenced;
            let info = cb.info.trim().to_string();
            let literal = cb.literal.clone();
            drop(data);

            render_code_block(out, &literal, if fenced { &info } else { "" }, rctx);
        }

        // -- Thematic break -------------------------------------------------
        NodeValue::ThematicBreak => {
            drop(data);
            let w = rctx.viewport_width.max(4);
            out.push(Line::from(Span::styled(
                "─".repeat(w),
                Style::default().fg(BLOCKQUOTE_COLOR),
            )));
        }

        // -- Table ----------------------------------------------------------
        NodeValue::Table(_) => {
            drop(data);
            render_table(node, ctx, out);
        }

        NodeValue::TableRow(_) | NodeValue::TableCell => {
            drop(data);
            // Handled inside render_table; no-op when encountered standalone.
        }

        // -- Raw HTML block -------------------------------------------------
        NodeValue::HtmlBlock(html) => {
            let literal = html.literal.clone();
            drop(data);
            for line in literal.lines() {
                let text = strip_html_tags(line);
                let text = text.trim();
                if !text.is_empty() {
                    out.push(Line::from(Span::styled(
                        text.to_string(),
                        Style::default().fg(BLOCKQUOTE_COLOR),
                    )));
                }
            }
        }

        // -- Catch-all: recurse into children -------------------------------
        _ => {
            drop(data);
            for child in node.children() {
                render_node(child, ctx, out, rctx);
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Code block renderer (with syntect highlighting)
// ---------------------------------------------------------------------------

fn render_code_block(
    out: &mut Vec<Line<'static>>,
    literal: &str,
    lang: &str,
    rctx: &RenderCtx<'_>,
) {
    let border_style = Style::default().fg(BLOCKQUOTE_COLOR);
    let inner_w = rctx.viewport_width.saturating_sub(2).max(4);
    let top = format!("┌{}┐", "─".repeat(inner_w));
    let bot = format!("└{}┘", "─".repeat(inner_w));

    out.push(Line::from(Span::styled(top, border_style)));

    let syntax_opt = if lang.is_empty() {
        None
    } else {
        rctx.ss
            .find_syntax_by_token(lang)
            .or_else(|| rctx.ss.find_syntax_by_extension(lang))
    };

    match syntax_opt {
        Some(syntax) => {
            let mut h = HighlightLines::new(syntax, rctx.theme);
            for raw_line in LinesWithEndings::from(literal) {
                let ranges = h.highlight_line(raw_line, rctx.ss).unwrap_or_default();
                let spans: Vec<Span<'static>> = ranges
                    .into_iter()
                    .map(|(style, text)| {
                        let fg =
                            Color::Rgb(style.foreground.r, style.foreground.g, style.foreground.b);
                        Span::styled(
                            text.trim_end_matches('\n').to_string(),
                            Style::default().fg(fg),
                        )
                    })
                    .collect();
                out.push(Line::from(spans));
            }
        }
        None => {
            let plain_style = Style::default().fg(CODE_FG).bg(CODE_BG);
            for code_line in literal.lines() {
                out.push(Line::from(Span::styled(
                    format!("  {}", code_line),
                    plain_style,
                )));
            }
        }
    }

    out.push(Line::from(Span::styled(bot, border_style)));
}

// ---------------------------------------------------------------------------
// List item helper
// ---------------------------------------------------------------------------

fn render_list_item<'a>(
    node: &'a AstNode<'a>,
    ctx: &Context,
    out: &mut Vec<Line<'static>>,
    list_type: ListType,
    item_num: u32,
    rctx: &RenderCtx<'_>,
) {
    // Determine if this is a task item by checking its NodeValue directly.
    // With `tasklist = true`, comrak uses TaskItem(Option<char>) instead of Item.
    let task_checked: Option<bool> = {
        let data = node.data.borrow();
        if let NodeValue::TaskItem(symbol) = &data.value {
            // None means unchecked ([ ]), Some(char) means checked ([x])
            Some(symbol.is_some())
        } else {
            None
        }
    };

    let indent_spaces = "  ".repeat(ctx.list_depth.saturating_sub(1));
    let prefix: String = if let Some(checked) = task_checked {
        let box_char = if checked { "☑ " } else { "☐ " };
        format!("{}  {}", indent_spaces, box_char)
    } else {
        match list_type {
            ListType::Bullet => format!("{}  • ", indent_spaces),
            ListType::Ordered => format!("{}  {}. ", indent_spaces, item_num),
        }
    };

    let mut inner: Vec<Line<'static>> = Vec::new();
    for child in node.children() {
        render_node(child, ctx, &mut inner, rctx);
    }

    let mut first = true;
    for line in inner {
        if first {
            let mut spans: Vec<Span<'static>> = vec![Span::raw(prefix.clone())];
            spans.extend(line.spans);
            out.push(Line::from(spans));
            first = false;
        } else {
            let indent = " ".repeat(UnicodeWidthStr::width(prefix.as_str()));
            let mut spans: Vec<Span<'static>> = vec![Span::raw(indent)];
            spans.extend(line.spans);
            out.push(Line::from(spans));
        }
    }

    // Empty item fallback.
    if first {
        out.push(Line::from(Span::raw(prefix)));
    }
}

// ---------------------------------------------------------------------------
// Table helpers
// ---------------------------------------------------------------------------

fn render_table<'a>(node: &'a AstNode<'a>, ctx: &Context, out: &mut Vec<Line<'static>>) {
    // Collect all rows as (is_header, Vec<Vec<Span>>).
    // In comrak, Table -> TableRow(bool) -> TableCell (flat, no TableHead/TableBody wrapper).
    // The bool in TableRow(bool) is true for the header row.
    let mut all_rows: Vec<(bool, Vec<Vec<Span<'static>>>)> = Vec::new();

    for child in node.children() {
        let data = child.data.borrow();
        if let NodeValue::TableRow(is_header) = data.value {
            drop(data);
            let mut cell_spans: Vec<Vec<Span<'static>>> = Vec::new();
            for cell in child.children() {
                let mut spans: Vec<Span<'static>> = Vec::new();
                for inline_node in cell.children() {
                    collect_inline(inline_node, ctx, Style::default(), out, &mut spans);
                }
                cell_spans.push(spans);
            }
            all_rows.push((is_header, cell_spans));
        } else {
            drop(data);
        }
    }

    if all_rows.is_empty() {
        return;
    }

    // Compute max text width per column
    let num_cols = all_rows
        .iter()
        .map(|(_, cells)| cells.len())
        .max()
        .unwrap_or(0);
    let mut col_widths: Vec<usize> = vec![1; num_cols];
    for (_, cells) in &all_rows {
        for (i, spans) in cells.iter().enumerate() {
            let w: usize = spans
                .iter()
                .map(|s| UnicodeWidthStr::width(s.content.as_ref()))
                .sum();
            if i < col_widths.len() {
                col_widths[i] = col_widths[i].max(w);
            }
        }
    }

    // Detect if any row is a header
    let has_header = all_rows.iter().any(|(is_hdr, _)| *is_hdr);

    // Render rows with padding
    let separator_style = Style::default().fg(BLOCKQUOTE_COLOR);

    // If no header, emit a top border before the first row
    if !has_header && !all_rows.is_empty() {
        let mut top_parts: Vec<Span<'static>> =
            vec![Span::styled("┌─".to_string(), separator_style)];
        for (i, &w) in col_widths.iter().enumerate() {
            if i > 0 {
                top_parts.push(Span::styled("─┬─".to_string(), separator_style));
            }
            top_parts.push(Span::styled("─".repeat(w), separator_style));
        }
        top_parts.push(Span::styled("─┐".to_string(), separator_style));
        out.push(Line::from(top_parts));
    }

    let mut header_done = false;

    for (is_header, cells) in &all_rows {
        let mut row_spans: Vec<Span<'static>> = vec![Span::raw("│ ")];
        for (i, spans) in cells.iter().enumerate() {
            if i > 0 {
                row_spans.push(Span::raw(" │ "));
            }
            let cell_len: usize = spans
                .iter()
                .map(|s| UnicodeWidthStr::width(s.content.as_ref()))
                .sum();
            let col_w = col_widths.get(i).copied().unwrap_or(1);
            row_spans.extend(spans.iter().cloned());
            // Pad with spaces after styled content
            if cell_len < col_w {
                row_spans.push(Span::raw(" ".repeat(col_w - cell_len)));
            }
        }
        row_spans.push(Span::raw(" │"));
        out.push(Line::from(row_spans));

        // After header row, emit a separator
        if *is_header && !header_done {
            header_done = true;
            let mut sep_parts: Vec<Span<'static>> =
                vec![Span::styled("├─".to_string(), separator_style)];
            for (i, &w) in col_widths.iter().enumerate() {
                if i > 0 {
                    sep_parts.push(Span::styled("─┼─".to_string(), separator_style));
                }
                sep_parts.push(Span::styled("─".repeat(w), separator_style));
            }
            sep_parts.push(Span::styled("─┤".to_string(), separator_style));
            out.push(Line::from(sep_parts));
        }
    }
}

// ---------------------------------------------------------------------------
// Paragraph word wrap helper
// ---------------------------------------------------------------------------

/// Wrap a flat list of spans into multiple Lines, breaking at word boundaries
/// so that no line exceeds `max_width` characters. Whitespace at wrap points
/// is consumed (not carried to the next line).
fn wrap_spans(spans: Vec<Span<'static>>, max_width: usize) -> Vec<Line<'static>> {
    if max_width == 0 {
        return vec![Line::from(spans)];
    }

    let mut lines: Vec<Line<'static>> = Vec::new();
    let mut current_line: Vec<Span<'static>> = Vec::new();
    let mut current_len: usize = 0;

    for span in spans {
        let style = span.style;
        let text = span.content.into_owned();

        // Split span text into words (preserving the style)
        for word in text.split_inclusive(' ') {
            let word_len = UnicodeWidthStr::width(word);

            if current_len + word_len > max_width && current_len > 0 {
                // Flush current line
                lines.push(Line::from(std::mem::take(&mut current_line)));
                current_len = 0;
                // Trim leading space from word if it starts with space
                let trimmed = word.trim_start();
                if trimmed.is_empty() {
                    continue;
                }
                let trimmed_len = UnicodeWidthStr::width(trimmed);
                current_line.push(Span::styled(trimmed.to_string(), style));
                current_len = trimmed_len;
            } else {
                current_line.push(Span::styled(word.to_string(), style));
                current_len += word_len;
            }
        }
    }

    if !current_line.is_empty() {
        lines.push(Line::from(current_line));
    }

    if lines.is_empty() {
        lines.push(Line::from(vec![]));
    }

    lines
}

// ---------------------------------------------------------------------------
// HTML tag stripping helper
// ---------------------------------------------------------------------------

/// Strip HTML tags from a string, returning visible text content.
/// This is a simple regex-free implementation sufficient for CommonMark HTML.
fn strip_html_tags(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut in_tag = false;
    for ch in s.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    out
}

// ---------------------------------------------------------------------------
// Inline span collector
// ---------------------------------------------------------------------------

fn collect_inline<'a>(
    node: &'a AstNode<'a>,
    ctx: &Context,
    base_style: Style,
    out: &mut Vec<Line<'static>>,
    spans: &mut Vec<Span<'static>>,
) {
    let data = node.data.borrow();
    let value = &data.value;

    match value {
        NodeValue::Text(text) => {
            let content = text.clone();
            drop(data);
            let style = apply_context_style(base_style, ctx);
            spans.push(Span::styled(content, style));
        }

        NodeValue::SoftBreak => {
            drop(data);
            spans.push(Span::raw(" "));
        }

        NodeValue::LineBreak => {
            drop(data);
            // Flush current spans as a completed line and start fresh.
            let finished = std::mem::take(spans);
            out.push(Line::from(finished));
        }

        NodeValue::Code(code) => {
            let literal = code.literal.clone();
            drop(data);
            spans.push(Span::styled(
                literal,
                Style::default().fg(CODE_FG).bg(CODE_BG),
            ));
        }

        NodeValue::Strong => {
            drop(data);
            let child_ctx = Context {
                bold: true,
                ..ctx.clone()
            };
            for child in node.children() {
                collect_inline(child, &child_ctx, base_style, out, spans);
            }
        }

        NodeValue::Emph => {
            drop(data);
            let child_ctx = Context {
                italic: true,
                ..ctx.clone()
            };
            for child in node.children() {
                collect_inline(child, &child_ctx, base_style, out, spans);
            }
        }

        NodeValue::Strikethrough => {
            drop(data);
            let child_ctx = Context {
                strikethrough: true,
                ..ctx.clone()
            };
            for child in node.children() {
                collect_inline(child, &child_ctx, base_style, out, spans);
            }
        }

        NodeValue::Link(_link) => {
            drop(data);
            let link_style = Style::default()
                .fg(LINK_COLOR)
                .add_modifier(Modifier::UNDERLINED);
            for child in node.children() {
                collect_inline(child, ctx, link_style, out, spans);
            }
        }

        NodeValue::Image(img) => {
            let title = img.title.clone();
            drop(data);
            let mut alt_spans: Vec<Span<'static>> = Vec::new();
            for child in node.children() {
                collect_inline(child, ctx, Style::default(), out, &mut alt_spans);
            }
            let alt_text: String = alt_spans.iter().map(|s| s.content.as_ref()).collect();
            let alt = if alt_text.is_empty() { title } else { alt_text };
            spans.push(Span::styled(
                format!("[img: {}]", alt),
                Style::default().fg(BLOCKQUOTE_COLOR),
            ));
        }

        NodeValue::HtmlInline(html) => {
            let content = html.clone();
            drop(data);
            let text = strip_html_tags(&content);
            if !text.is_empty() {
                spans.push(Span::styled(text, Style::default().fg(BLOCKQUOTE_COLOR)));
            }
        }

        NodeValue::Escaped => {
            drop(data);
            for child in node.children() {
                collect_inline(child, ctx, base_style, out, spans);
            }
        }

        NodeValue::Superscript => {
            drop(data);
            // Render as ^content since terminals lack true superscript
            spans.push(Span::styled("^".to_string(), Style::default()));
            for child in node.children() {
                collect_inline(child, ctx, base_style, out, spans);
            }
        }

        _ => {
            drop(data);
            for child in node.children() {
                collect_inline(child, ctx, base_style, out, spans);
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Style helpers
// ---------------------------------------------------------------------------

fn heading_style(level: u8) -> (String, Style) {
    match level {
        1 => (
            "█ ".to_string(),
            Style::default().fg(H1_COLOR).add_modifier(Modifier::BOLD),
        ),
        2 => (
            "▌ ".to_string(),
            Style::default().fg(H2_COLOR).add_modifier(Modifier::BOLD),
        ),
        3 => (
            "  ▸ ".to_string(),
            Style::default().fg(H3_COLOR).add_modifier(Modifier::BOLD),
        ),
        4 => (
            "    · ".to_string(),
            Style::default().fg(H4_COLOR).add_modifier(Modifier::BOLD),
        ),
        5 => ("      - ".to_string(), Style::default().fg(H5_COLOR)),
        _ => ("        ~ ".to_string(), Style::default().fg(H6_COLOR)),
    }
}

fn apply_context_style(mut style: Style, ctx: &Context) -> Style {
    if ctx.bold {
        style = style.add_modifier(Modifier::BOLD);
    }
    if ctx.italic {
        style = style.add_modifier(Modifier::ITALIC);
    }
    if ctx.strikethrough {
        style = style.add_modifier(Modifier::CROSSED_OUT);
    }
    if ctx.blockquote {
        style = style.fg(BLOCKQUOTE_COLOR);
    }
    style
}

// ---------------------------------------------------------------------------
// Unit tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::style::Modifier;

    fn lines_from(src: &str) -> Vec<String> {
        src.lines().map(|l| l.to_string()).collect()
    }

    fn span_text(line: &Line<'_>) -> String {
        line.spans.iter().map(|s| s.content.as_ref()).collect()
    }

    fn first_span<'a>(lines: &'a [Line<'static>], idx: usize) -> &'a Span<'static> {
        &lines[idx].spans[0]
    }

    fn any_span<F: Fn(&Span<'static>) -> bool>(line: &Line<'static>, pred: F) -> bool {
        line.spans.iter().any(pred)
    }

    // -- Empty input --------------------------------------------------------

    #[test]
    fn test_empty_input_returns_empty() {
        let result = render(&[], 80);
        assert!(result.is_empty(), "empty input should produce no lines");
    }

    // -- Plain text round-trip ----------------------------------------------

    #[test]
    fn test_plain_text_roundtrip() {
        let input = lines_from("Hello, world!");
        let result = render(&input, 80);
        assert!(!result.is_empty());
        let combined: String = result
            .iter()
            .map(|l| span_text(l))
            .collect::<Vec<_>>()
            .join("");
        assert!(combined.contains("Hello, world!"), "got: {:?}", combined);
    }

    // -- Headings -----------------------------------------------------------

    #[test]
    fn test_h1_bold_colored() {
        let result = render(&lines_from("# Hello"), 80);
        assert!(!result.is_empty());
        let span = first_span(&result, 0);
        assert!(
            span.style.add_modifier.contains(Modifier::BOLD),
            "H1 prefix must be bold"
        );
        assert_eq!(span.style.fg, Some(H1_COLOR), "H1 must use H1_COLOR");
    }

    #[test]
    fn test_h2_bold_colored() {
        let result = render(&lines_from("## World"), 80);
        assert!(!result.is_empty());
        let span = first_span(&result, 0);
        assert!(span.style.add_modifier.contains(Modifier::BOLD));
        assert_eq!(span.style.fg, Some(H2_COLOR));
    }

    #[test]
    fn test_h3_bold_colored() {
        let result = render(&lines_from("### Section"), 80);
        assert!(!result.is_empty());
        let span = first_span(&result, 0);
        assert!(span.style.add_modifier.contains(Modifier::BOLD));
        assert_eq!(span.style.fg, Some(H3_COLOR));
    }

    #[test]
    fn test_h4_colored() {
        let result = render(&lines_from("#### Sub"), 80);
        assert!(!result.is_empty());
        let span = first_span(&result, 0);
        assert_eq!(span.style.fg, Some(H4_COLOR));
    }

    #[test]
    fn test_h5_colored() {
        let result = render(&lines_from("##### H5 heading"), 80);
        assert!(!result.is_empty());
        let span = first_span(&result, 0);
        assert_eq!(
            span.style.fg,
            Some(H5_COLOR),
            "H5 must use H5_COLOR; got: {:?}",
            span.style.fg
        );
        // H5 should NOT be bold
        assert!(
            !span.style.add_modifier.contains(Modifier::BOLD),
            "H5 prefix must not be bold"
        );
    }

    #[test]
    fn test_h6_colored() {
        let result = render(&lines_from("###### H6 heading"), 80);
        assert!(!result.is_empty());
        let span = first_span(&result, 0);
        assert_eq!(
            span.style.fg,
            Some(H6_COLOR),
            "H6 must use H6_COLOR; got: {:?}",
            span.style.fg
        );
        // H6 should NOT be bold
        assert!(
            !span.style.add_modifier.contains(Modifier::BOLD),
            "H6 prefix must not be bold"
        );
    }

    // -- Inline emphasis ----------------------------------------------------

    #[test]
    fn test_bold_modifier() {
        let result = render(&lines_from("**bold text**"), 80);
        assert!(!result.is_empty());
        assert!(
            any_span(&result[0], |s| s
                .style
                .add_modifier
                .contains(Modifier::BOLD)),
            "bold text must carry BOLD modifier"
        );
    }

    #[test]
    fn test_italic_modifier() {
        let result = render(&lines_from("*italic text*"), 80);
        assert!(!result.is_empty());
        assert!(
            any_span(&result[0], |s| s
                .style
                .add_modifier
                .contains(Modifier::ITALIC)),
            "italic text must carry ITALIC modifier"
        );
    }

    #[test]
    fn test_strikethrough_modifier() {
        let result = render(&lines_from("~~struck~~"), 80);
        assert!(!result.is_empty());
        assert!(
            any_span(&result[0], |s| s
                .style
                .add_modifier
                .contains(Modifier::CROSSED_OUT)),
            "strikethrough must carry CROSSED_OUT modifier"
        );
    }

    // -- Inline code --------------------------------------------------------

    #[test]
    fn test_inline_code_colors() {
        let result = render(&lines_from("Use `cargo build` here"), 80);
        assert!(!result.is_empty());
        assert!(
            any_span(&result[0], |s| s.style.fg == Some(CODE_FG)
                && s.style.bg == Some(CODE_BG)),
            "inline code must use CODE_FG / CODE_BG"
        );
    }

    // -- Code block ---------------------------------------------------------

    #[test]
    fn test_fenced_code_block_borders() {
        let result = render(&lines_from("```\nfn main() {}\n```"), 40);
        assert!(
            result.len() >= 3,
            "code block needs top border, content, bottom border"
        );
        let top_text = span_text(&result[0]);
        assert!(top_text.contains('┌'), "top border missing: {:?}", top_text);
        let bot_text = span_text(result.last().unwrap_or(&Line::from("")));
        assert!(
            bot_text.contains('└'),
            "bottom border missing: {:?}",
            bot_text
        );
    }

    #[test]
    fn test_fenced_code_block_with_language() {
        // Should not panic; syntect highlights Rust.
        let result = render(&lines_from("```rust\nlet x = 1;\n```"), 60);
        assert!(result.len() >= 3);
        let top_text = span_text(&result[0]);
        assert!(top_text.contains('┌'));
    }

    // -- Thematic break -----------------------------------------------------

    #[test]
    fn test_thematic_break_produces_rule() {
        let result = render(&lines_from("---"), 20);
        assert!(
            result.iter().any(|l| span_text(l).contains('─')),
            "horizontal rule must produce ─ characters"
        );
    }

    // -- Block quote --------------------------------------------------------

    #[test]
    fn test_blockquote_bar_prefix() {
        let result = render(&lines_from("> Some quoted text"), 80);
        assert!(!result.is_empty());
        assert!(
            result
                .iter()
                .any(|l| { l.spans.first().map_or(false, |s| s.content.contains('│')) }),
            "blockquote must have │ bar prefix"
        );
    }

    // -- Lists --------------------------------------------------------------

    #[test]
    fn test_unordered_list_bullet() {
        let result = render(&lines_from("- item one\n- item two"), 80);
        assert!(
            result.iter().any(|l| span_text(l).contains('•')),
            "unordered list must use • bullet"
        );
    }

    #[test]
    fn test_ordered_list_numbers() {
        let result = render(&lines_from("1. first\n2. second"), 80);
        assert!(
            result.iter().any(|l| span_text(l).contains("1.")),
            "ordered list must use numbered prefix"
        );
        assert!(
            result.iter().any(|l| span_text(l).contains("2.")),
            "ordered list must number second item"
        );
    }

    // -- Task list checkboxes (T-95) ----------------------------------------

    #[test]
    fn test_task_list_unchecked() {
        let result = render(&lines_from("- [ ] todo item"), 80);
        let all = result
            .iter()
            .map(|l| span_text(l))
            .collect::<Vec<_>>()
            .join("");
        assert!(
            all.contains('☐'),
            "unchecked task must show ☐, got: {:?}",
            all
        );
    }

    #[test]
    fn test_task_list_checked() {
        let result = render(&lines_from("- [x] done item"), 80);
        let all = result
            .iter()
            .map(|l| span_text(l))
            .collect::<Vec<_>>()
            .join("");
        assert!(
            all.contains('☑'),
            "checked task must show ☑, got: {:?}",
            all
        );
    }

    // -- Nested list indentation (T-96) ------------------------------------

    #[test]
    fn test_nested_list_indented() {
        let src = "- outer\n  - inner";
        let result = render(&lines_from(src), 80);
        let texts: Vec<String> = result.iter().map(|l| span_text(l)).collect();
        // Find lines with "outer" and "inner"
        let outer_line = texts
            .iter()
            .find(|t| t.contains("outer"))
            .expect("outer missing");
        let inner_line = texts
            .iter()
            .find(|t| t.contains("inner"))
            .expect("inner missing");
        // Inner should have more leading spaces than outer
        let outer_spaces = outer_line.chars().take_while(|c| c.is_whitespace()).count();
        let inner_spaces = inner_line.chars().take_while(|c| c.is_whitespace()).count();
        assert!(
            inner_spaces > outer_spaces,
            "inner list item should be indented more than outer; outer={:?}, inner={:?}",
            outer_line,
            inner_line
        );
    }

    // -- Link ---------------------------------------------------------------

    #[test]
    fn test_link_colored_and_underlined() {
        let result = render(&lines_from("[click here](https://example.com)"), 80);
        assert!(!result.is_empty());
        assert!(
            any_span(&result[0], |s| {
                s.style.fg == Some(LINK_COLOR)
                    && s.style.add_modifier.contains(Modifier::UNDERLINED)
            }),
            "link text must be LINK_COLOR and underlined"
        );
    }

    // -- Theme fallback -----------------------------------------------------

    /// Verify that the renderer does not panic when processing a fenced code
    /// block regardless of whether "base16-ocean.dark" is present in the
    /// ThemeSet.  The safe `.get()` / `.values().next()` / `unwrap_or_default`
    /// chain must always yield a usable Theme.
    #[test]
    fn test_fenced_code_block_does_not_panic_with_theme() {
        let src = "```rust\nfn hello() -> &'static str {\n    \"world\"\n}\n```";
        // Must not panic; result must have borders and at least one content line.
        let result = render(&lines_from(src), 80);
        assert!(
            result.len() >= 3,
            "expected top border + content + bottom border"
        );
        let top = span_text(&result[0]);
        let bot = span_text(result.last().unwrap_or(&Line::from("")));
        assert!(top.contains('┌'), "top border missing");
        assert!(bot.contains('└'), "bottom border missing");
    }

    // -- Multiple paragraphs ------------------------------------------------

    #[test]
    fn test_two_paragraphs_both_present() {
        let result = render(&lines_from("First paragraph\n\nSecond paragraph"), 80);
        let all_text: String = result
            .iter()
            .map(|l| span_text(l))
            .collect::<Vec<_>>()
            .join(" ");
        assert!(all_text.contains("First"), "first paragraph missing");
        assert!(all_text.contains("Second"), "second paragraph missing");
    }

    // -- Table cell styles --------------------------------------------------

    #[test]
    fn test_table_cell_bold_preserved() {
        let src = "| **bold** | normal |";
        let result = render(&lines_from(src), 80);
        assert!(!result.is_empty());
        assert!(
            any_span(&result[0], |s| s
                .style
                .add_modifier
                .contains(Modifier::BOLD)),
            "bold style must be preserved in table cell"
        );
        // Ensure table formatting is present
        let text = span_text(&result[0]);
        assert!(text.contains('|'), "table formatting missing");
    }

    #[test]
    fn test_table_cell_italic_preserved() {
        let src = "| *italic* | plain |";
        let result = render(&lines_from(src), 80);
        assert!(!result.is_empty());
        assert!(
            any_span(&result[0], |s| s
                .style
                .add_modifier
                .contains(Modifier::ITALIC)),
            "italic style must be preserved in table cell"
        );
    }

    #[test]
    fn test_table_cell_code_preserved() {
        let src = "| `code` | text |";
        let result = render(&lines_from(src), 80);
        assert!(!result.is_empty());
        assert!(
            any_span(&result[0], |s| s.style.fg == Some(CODE_FG)
                && s.style.bg == Some(CODE_BG)),
            "code style must be preserved in table cell"
        );
    }

    #[test]
    fn test_table_cell_strikethrough_preserved() {
        let src = "| ~~struck~~ | normal |";
        let result = render(&lines_from(src), 80);
        assert!(!result.is_empty());
        assert!(
            any_span(&result[0], |s| s
                .style
                .add_modifier
                .contains(Modifier::CROSSED_OUT)),
            "strikethrough style must be preserved in table cell"
        );
    }

    #[test]
    fn test_table_cell_link_preserved() {
        let src = "| [link](http://example.com) | text |";
        let result = render(&lines_from(src), 80);
        assert!(!result.is_empty());
        assert!(
            any_span(&result[0], |s| {
                s.style.fg == Some(LINK_COLOR)
                    && s.style.add_modifier.contains(Modifier::UNDERLINED)
            }),
            "link style must be preserved in table cell"
        );
    }

    #[test]
    fn test_table_multiple_cells_with_styles() {
        let src = "| **bold** | *italic* | `code` |";
        let result = render(&lines_from(src), 80);
        assert!(!result.is_empty());
        let line = &result[0];
        let mut bold_found = false;
        let mut italic_found = false;
        let mut code_found = false;
        for span in &line.spans {
            if span.style.add_modifier.contains(Modifier::BOLD) {
                bold_found = true;
            }
            if span.style.add_modifier.contains(Modifier::ITALIC) {
                italic_found = true;
            }
            if span.style.fg == Some(CODE_FG) && span.style.bg == Some(CODE_BG) {
                code_found = true;
            }
        }
        assert!(bold_found, "bold style missing in multi-cell table");
        assert!(italic_found, "italic style missing in multi-cell table");
        assert!(code_found, "code style missing in multi-cell table");
    }

    #[test]
    fn test_table_empty_cells() {
        let src = "| | empty |";
        let result = render(&lines_from(src), 80);
        assert!(!result.is_empty());
        let text = span_text(&result[0]);
        assert!(
            text.contains('|'),
            "table formatting missing for empty cells"
        );
    }

    // -- T-97: Table alignment + header separator ---------------------------

    #[test]
    fn test_table_has_header_separator() {
        let src = "| A | B |\n|---|---|\n| 1 | 2 |";
        let result = render(&lines_from(src), 80);
        let texts: Vec<String> = result.iter().map(|l| span_text(l)).collect();
        assert!(
            texts.iter().any(|t| t.contains('├') || t.contains('┼')),
            "table must have header separator; got: {:?}",
            texts
        );
    }

    #[test]
    fn test_table_columns_padded() {
        // Column A has "Short" (5) and "A longer value" (14) — header should be padded
        let src = "| Short | B |\n|---|---|\n| A longer value | x |";
        let result = render(&lines_from(src), 80);
        // Both rows should have the same visual structure
        assert!(!result.is_empty());
        // The header row "Short" cell should be padded to match "A longer value" width
        // Check that the header row text is longer than just "| Short | B |"
        let header_text = span_text(&result[0]);
        assert!(
            header_text.len() > "│ Short │ B │".len(),
            "header cells should be padded; got: {:?}",
            header_text
        );
    }

    // -- T-66: Code block edge cases ------------------------------------------

    #[test]
    fn test_fenced_code_block_empty() {
        // Empty content between fences — must not panic.
        // An empty block has no code lines to style, so we only assert no crash.
        let result = render(&lines_from("```\n```"), 40);
        // Result may be empty (no content to render) or non-empty (block markers);
        // either is fine as long as we reach this line without panicking.
        let _ = result;
    }

    #[test]
    fn test_fenced_code_block_unsupported_language() {
        // "xyzzy" is not a language known to syntect — falls through to plain renderer
        let result = render(&lines_from("```xyzzy\nfoo\n```"), 40);
        assert!(!result.is_empty(), "unsupported language must not panic");
        let all_text: String = result
            .iter()
            .map(|l| span_text(l))
            .collect::<Vec<_>>()
            .join("\n");
        assert!(
            all_text.contains("foo"),
            "content 'foo' must appear in output; got: {:?}",
            all_text
        );
    }

    #[test]
    fn test_fenced_code_block_very_long_line() {
        // 200-character line inside a fenced block — must not panic and content must appear
        let long_line = "x".repeat(200);
        let src = format!("```\n{}\n```", long_line);
        let result = render(&lines_from(&src), 80);
        assert!(
            !result.is_empty(),
            "very long line in code block must produce non-empty output"
        );
        // The content character 'x' must appear somewhere in the rendered spans
        let all_text: String = result
            .iter()
            .map(|l| span_text(l))
            .collect::<Vec<_>>()
            .join("");
        assert!(
            all_text.contains('x'),
            "long line content must be represented in output; got: {:?}",
            &all_text[..all_text.len().min(100)]
        );
    }

    #[test]
    fn test_inline_code_in_paragraph() {
        // Inline code span must have CODE_FG color set
        let result = render(&lines_from("this is `code` text"), 80);
        assert!(!result.is_empty());
        assert!(
            any_span(&result[0], |s| s.style.fg == Some(CODE_FG)),
            "inline code must have CODE_FG color; spans: {:?}",
            result[0]
                .spans
                .iter()
                .map(|s| s.style.fg)
                .collect::<Vec<_>>()
        );
    }

    // -- T-98: Paragraph word wrap ------------------------------------------

    #[test]
    fn test_paragraph_wraps_long_line() {
        // 10-word sentence, each word is "word" (4 chars) + space = 5 chars × 10 = 50 chars
        // Wrap at width=20 should produce multiple lines
        let src = "word word word word word word word word word word";
        let result = render(&lines_from(src), 20);
        assert!(
            result.len() > 1,
            "long paragraph must wrap to multiple lines at width=20, got {} lines",
            result.len()
        );
    }

    #[test]
    fn test_paragraph_no_wrap_short_line() {
        let src = "short line";
        let result = render(&lines_from(src), 80);
        assert_eq!(result.len(), 1, "short paragraph must stay on one line");
    }

    #[test]
    fn test_paragraph_wrap_preserves_content() {
        let words = "alpha beta gamma delta epsilon";
        let result = render(&lines_from(words), 15);
        let all_text: String = result
            .iter()
            .map(|l| span_text(l))
            .collect::<Vec<_>>()
            .join(" ");
        for word in words.split_whitespace() {
            assert!(
                all_text.contains(word),
                "word {:?} lost after wrapping",
                word
            );
        }
    }

    #[test]
    fn test_paragraph_word_longer_than_max_width() {
        // A single word longer than max_width must not be dropped or split mid-word.
        let src = "superlongword";
        let result = render(&lines_from(src), 5);
        let all_text: String = result
            .iter()
            .map(|l| span_text(l))
            .collect::<Vec<_>>()
            .join("");
        assert!(
            all_text.contains("superlongword"),
            "word longer than viewport must still appear in output; got: {:?}",
            all_text
        );
    }

    // -- T-99: unicode-width for CJK/emoji ----------------------------------

    #[test]
    fn test_table_unicode_cell_width() {
        // CJK chars are width-2; table should not panic and should produce output
        let src = "| 日本語 | text |\n|---|---|\n| a | b |";
        let result = render(&lines_from(src), 80);
        assert!(
            !result.is_empty(),
            "table with CJK content must produce output"
        );
    }

    // -- T-101: HTML block/inline tag stripping -----------------------------

    #[test]
    fn test_html_block_tags_stripped() {
        let src = "<p>Hello world</p>";
        let result = render(&lines_from(src), 80);
        let all = result
            .iter()
            .map(|l| span_text(l))
            .collect::<Vec<_>>()
            .join("");
        assert!(
            all.contains("Hello world"),
            "HTML block text must be shown; got: {:?}",
            all
        );
        assert!(
            !all.contains('<'),
            "HTML tags must be stripped; got: {:?}",
            all
        );
    }

    #[test]
    fn test_html_block_empty_tags_hidden() {
        // A tag-only line like "<br>" should produce no output line
        let src = "<br>";
        let result = render(&lines_from(src), 80);
        // Either empty or whitespace-only — no visible content
        let all = result
            .iter()
            .map(|l| span_text(l))
            .collect::<Vec<_>>()
            .join("")
            .trim()
            .to_string();
        assert!(
            all.is_empty(),
            "empty HTML tag must produce no visible output; got: {:?}",
            all
        );
    }

    // -- T-102: Superscript -------------------------------------------------

    #[test]
    fn test_superscript_no_panic() {
        let src = "E = mc^2^";
        let result = render(&lines_from(src), 80);
        assert!(!result.is_empty(), "superscript must not panic");
        let all = result
            .iter()
            .map(|l| span_text(l))
            .collect::<Vec<_>>()
            .join("");
        assert!(all.contains("mc"), "superscript base text must appear");
    }

    // -- T-103: Table with no header row ------------------------------------

    #[test]
    fn test_table_no_header_no_panic() {
        // A table-like structure with no header (just data rows)
        // This is not standard GFM — GFM requires a header. Test that the renderer
        // handles whatever comrak emits gracefully.
        let src = "| a | b |\n| 1 | 2 |";
        let result = render(&lines_from(src), 80);
        // Must not panic; may produce 0 or more lines
        let _ = result;
    }
}
