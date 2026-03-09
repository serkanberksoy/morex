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
            let mut item_num = 1u32;
            for child in node.children() {
                render_list_item(child, ctx, out, list_type, item_num, rctx);
                item_num += 1;
            }
        }

        NodeValue::Item(_) => {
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
                out.push(Line::from(spans));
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

        NodeValue::TableRow(_) => {
            drop(data);
            render_table_row_direct(node, ctx, out);
        }

        NodeValue::TableCell => {
            drop(data);
            // Cells are handled inside row rendering.
        }

        // -- Raw HTML block -------------------------------------------------
        NodeValue::HtmlBlock(html) => {
            let literal = html.literal.clone();
            drop(data);
            for line in literal.lines() {
                out.push(Line::from(Span::styled(
                    line.to_string(),
                    Style::default().fg(BLOCKQUOTE_COLOR),
                )));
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
    let prefix: String = match list_type {
        ListType::Bullet => "  • ".to_string(),
        ListType::Ordered => format!("  {}. ", item_num),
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
            let indent = " ".repeat(prefix.len());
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
    for child in node.children() {
        let data = child.data.borrow();
        match &data.value {
            NodeValue::TableRow(_) => {
                drop(data);
                render_table_row_direct(child, ctx, out);
            }
            _ => {
                // TableHead / TableBody — recurse one level.
                drop(data);
                for grandchild in child.children() {
                    let gdata = grandchild.data.borrow();
                    if let NodeValue::TableRow(_) = &gdata.value {
                        drop(gdata);
                        render_table_row_direct(grandchild, ctx, out);
                    } else {
                        drop(gdata);
                    }
                }
            }
        }
    }
}

fn render_table_row_direct<'a>(node: &'a AstNode<'a>, ctx: &Context, out: &mut Vec<Line<'static>>) {
    let mut cell_spans: Vec<Vec<Span<'static>>> = Vec::new();
    for cell in node.children() {
        let mut spans: Vec<Span<'static>> = Vec::new();
        for child in cell.children() {
            collect_inline(child, ctx, Style::default(), out, &mut spans);
        }
        cell_spans.push(spans);
    }
    if !cell_spans.is_empty() {
        let mut row_spans: Vec<Span<'static>> = vec![Span::raw("| ")];
        for (i, spans) in cell_spans.iter().enumerate() {
            if i > 0 {
                row_spans.push(Span::raw(" | "));
            }
            row_spans.extend(spans.iter().cloned());
        }
        row_spans.push(Span::raw(" |"));
        out.push(Line::from(row_spans));
    }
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
            spans.push(Span::styled(content, Style::default().fg(BLOCKQUOTE_COLOR)));
        }

        NodeValue::Escaped => {
            drop(data);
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
        _ => (
            "    · ".to_string(),
            Style::default().fg(H4_COLOR).add_modifier(Modifier::BOLD),
        ),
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
            text.contains("|"),
            "table formatting missing for empty cells"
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
}
