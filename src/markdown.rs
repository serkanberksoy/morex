use comrak::{
    nodes::{AstNode, NodeValue},
    Arena, Options,
};
use ratatui::{
    style::{Color, Modifier, Style},
    text::{Line, Span},
};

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
// Public entry point
// ---------------------------------------------------------------------------

/// Render markdown source text into ratatui `Line`s ready for display.
pub fn render(source: &str) -> Vec<Line<'static>> {
    let arena = Arena::new();
    let mut opts = Options::default();
    opts.extension.strikethrough = true;
    opts.extension.table = true;
    opts.extension.autolink = true;

    let root = comrak::parse_document(&arena, source, &opts);

    let mut out: Vec<Line<'static>> = Vec::new();
    let ctx = Context::default();
    render_node(root, &ctx, &mut out);
    out
}

// ---------------------------------------------------------------------------
// Recursive AST walker
// ---------------------------------------------------------------------------

fn render_node<'a>(node: &'a AstNode<'a>, ctx: &Context, out: &mut Vec<Line<'static>>) {
    let data = node.data.borrow();
    let value = &data.value;

    match value {
        // ------------------------------------------------------------------ //
        // Block containers that we handle by iterating children ourselves     //
        // ------------------------------------------------------------------ //
        NodeValue::Document => {
            drop(data);
            for child in node.children() {
                render_node(child, ctx, out);
            }
        }

        NodeValue::BlockQuote => {
            drop(data);
            let mut inner: Vec<Line<'static>> = Vec::new();
            let child_ctx = Context {
                blockquote: true,
                ..ctx.clone()
            };
            for child in node.children() {
                render_node(child, &child_ctx, &mut inner);
            }
            for line in inner {
                // Prepend "│ " in DarkGray to every line coming out of the blockquote
                let mut spans: Vec<Span<'static>> = vec![Span::styled(
                    "│ ",
                    Style::default().fg(Color::DarkGray),
                )];
                spans.extend(line.spans);
                out.push(Line::from(spans));
            }
        }

        NodeValue::List(list) => {
            let list_type = list.list_type;
            drop(data);
            let mut item_num = 1u32;
            for child in node.children() {
                render_list_item(child, ctx, out, list_type, item_num);
                item_num += 1;
            }
        }

        NodeValue::Item(_) => {
            // Items are handled by the List branch above; if we somehow land
            // here fall through to children.
            drop(data);
            for child in node.children() {
                render_node(child, ctx, out);
            }
        }

        // ------------------------------------------------------------------ //
        // Headings                                                             //
        // ------------------------------------------------------------------ //
        NodeValue::Heading(heading) => {
            let level = heading.level;
            drop(data);

            let (prefix, style) = heading_style(level);

            let mut spans: Vec<Span<'static>> = vec![Span::styled(prefix, style)];

            // Collect inline content of the heading
            let mut inline_spans: Vec<Span<'static>> = Vec::new();
            for child in node.children() {
                collect_inline(child, ctx, style, &mut inline_spans);
            }
            spans.extend(inline_spans);
            out.push(Line::from(spans));
        }

        // ------------------------------------------------------------------ //
        // Paragraph                                                            //
        // ------------------------------------------------------------------ //
        NodeValue::Paragraph => {
            drop(data);
            let mut spans: Vec<Span<'static>> = Vec::new();
            for child in node.children() {
                collect_inline(child, ctx, Style::default(), &mut spans);
            }
            if !spans.is_empty() {
                out.push(Line::from(spans));
            }
        }

        // ------------------------------------------------------------------ //
        // Code block                                                           //
        // ------------------------------------------------------------------ //
        NodeValue::CodeBlock(cb) => {
            let literal = cb.literal.clone();
            drop(data);

            let border_style = Style::default().fg(Color::DarkGray);
            let border_line = format!("  ┌{}┐", "──".repeat(29));
            let border_close = format!("  └{}┘", "──".repeat(29));

            out.push(Line::from(Span::styled(border_line, border_style)));
            for code_line in literal.lines() {
                let text = format!("  {}", code_line);
                out.push(Line::from(Span::styled(
                    text,
                    Style::default().fg(Color::Green).bg(Color::Reset),
                )));
            }
            out.push(Line::from(Span::styled(border_close, border_style)));
        }

        // ------------------------------------------------------------------ //
        // Thematic break (---)                                                 //
        // ------------------------------------------------------------------ //
        NodeValue::ThematicBreak => {
            drop(data);
            out.push(Line::from(Span::styled(
                "─".repeat(60),
                Style::default().fg(Color::DarkGray),
            )));
        }

        // ------------------------------------------------------------------ //
        // Table (basic: pipe-separated rows)                                   //
        // ------------------------------------------------------------------ //
        NodeValue::Table(_) => {
            drop(data);
            for child in node.children() {
                render_table_row(child, ctx, out);
            }
        }

        NodeValue::TableRow(_) => {
            drop(data);
            render_table_row_direct(node, ctx, out);
        }

        NodeValue::TableCell => {
            drop(data);
            // Cells are handled inside row rendering
        }

        NodeValue::HtmlBlock(html) => {
            // Render raw HTML blocks as plain DarkGray text
            let literal = html.literal.clone();
            drop(data);
            for line in literal.lines() {
                out.push(Line::from(Span::styled(
                    line.to_string(),
                    Style::default().fg(Color::DarkGray),
                )));
            }
        }

        // ------------------------------------------------------------------ //
        // Inline nodes at block level (shouldn't normally occur, handle safely)//
        // ------------------------------------------------------------------ //
        _ => {
            drop(data);
            // For any unrecognised block node, recurse into children
            for child in node.children() {
                render_node(child, ctx, out);
            }
        }
    }
}

// ---------------------------------------------------------------------------
// List item helper
// ---------------------------------------------------------------------------

fn render_list_item<'a>(
    node: &'a AstNode<'a>,
    ctx: &Context,
    out: &mut Vec<Line<'static>>,
    list_type: comrak::nodes::ListType,
    item_num: u32,
) {
    let prefix: String = match list_type {
        comrak::nodes::ListType::Bullet => "  • ".to_string(),
        comrak::nodes::ListType::Ordered => format!("  {}. ", item_num),
    };

    let mut first = true;
    let mut inner: Vec<Line<'static>> = Vec::new();
    for child in node.children() {
        render_node(child, ctx, &mut inner);
    }

    for line in inner {
        if first {
            let mut spans: Vec<Span<'static>> =
                vec![Span::raw(prefix.clone())];
            spans.extend(line.spans);
            out.push(Line::from(spans));
            first = false;
        } else {
            // Continuation lines indented to match prefix width
            let indent = " ".repeat(prefix.len());
            let mut spans: Vec<Span<'static>> = vec![Span::raw(indent)];
            spans.extend(line.spans);
            out.push(Line::from(spans));
        }
    }

    // If item was empty
    if first {
        out.push(Line::from(Span::raw(prefix)));
    }
}

// ---------------------------------------------------------------------------
// Table row helpers
// ---------------------------------------------------------------------------

fn render_table_row<'a>(node: &'a AstNode<'a>, ctx: &Context, out: &mut Vec<Line<'static>>) {
    let data = node.data.borrow();
    match &data.value {
        NodeValue::TableRow(_) => {
            drop(data);
            render_table_row_direct(node, ctx, out);
        }
        _ => {
            drop(data);
        }
    }
}

fn render_table_row_direct<'a>(
    node: &'a AstNode<'a>,
    ctx: &Context,
    out: &mut Vec<Line<'static>>,
) {
    let mut cell_texts: Vec<String> = Vec::new();
    for cell in node.children() {
        let mut spans: Vec<Span<'static>> = Vec::new();
        for child in cell.children() {
            collect_inline(child, ctx, Style::default(), &mut spans);
        }
        let text: String = spans.iter().map(|s| s.content.as_ref()).collect();
        cell_texts.push(text);
    }
    if !cell_texts.is_empty() {
        let row_text = format!("| {} |", cell_texts.join(" | "));
        out.push(Line::raw(row_text));
    }
}

// ---------------------------------------------------------------------------
// Inline span collector
// ---------------------------------------------------------------------------

fn collect_inline<'a>(
    node: &'a AstNode<'a>,
    ctx: &Context,
    base_style: Style,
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
            // Signal a hard line break — caller will get a space; caller
            // is responsible for splitting if needed. For now emit a space.
            spans.push(Span::raw(" "));
        }

        NodeValue::Code(code) => {
            let literal = code.literal.clone();
            drop(data);
            spans.push(Span::styled(
                literal,
                Style::default().fg(Color::Yellow).bg(Color::DarkGray),
            ));
        }

        NodeValue::Strong => {
            drop(data);
            let child_ctx = Context {
                bold: true,
                ..ctx.clone()
            };
            for child in node.children() {
                collect_inline(child, &child_ctx, base_style, spans);
            }
        }

        NodeValue::Emph => {
            drop(data);
            let child_ctx = Context {
                italic: true,
                ..ctx.clone()
            };
            for child in node.children() {
                collect_inline(child, &child_ctx, base_style, spans);
            }
        }

        NodeValue::Strikethrough => {
            drop(data);
            let child_ctx = Context {
                strikethrough: true,
                ..ctx.clone()
            };
            for child in node.children() {
                collect_inline(child, &child_ctx, base_style, spans);
            }
        }

        NodeValue::Link(_link) => {
            // Render link text in blue + underline; ignore URL
            drop(data);
            let link_style = Style::default()
                .fg(Color::Blue)
                .add_modifier(Modifier::UNDERLINED);
            for child in node.children() {
                collect_inline(child, ctx, link_style, spans);
            }
        }

        NodeValue::Image(img) => {
            let title = img.title.clone();
            drop(data);
            // Collect alt text from children
            let mut alt_spans: Vec<Span<'static>> = Vec::new();
            for child in node.children() {
                collect_inline(child, ctx, Style::default(), &mut alt_spans);
            }
            let alt_text: String = alt_spans.iter().map(|s| s.content.as_ref()).collect();
            let alt = if alt_text.is_empty() { title } else { alt_text };
            let display = format!("[img: {}]", alt);
            spans.push(Span::styled(
                display,
                Style::default().fg(Color::DarkGray),
            ));
        }

        NodeValue::HtmlInline(html) => {
            let content = html.clone();
            drop(data);
            spans.push(Span::styled(
                content,
                Style::default().fg(Color::DarkGray),
            ));
        }

        NodeValue::Escaped => {
            drop(data);
            for child in node.children() {
                collect_inline(child, ctx, base_style, spans);
            }
        }

        _ => {
            drop(data);
            for child in node.children() {
                collect_inline(child, ctx, base_style, spans);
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
            Style::default()
                .fg(Color::Cyan)
                .add_modifier(Modifier::BOLD),
        ),
        2 => (
            "▌ ".to_string(),
            Style::default()
                .fg(Color::Blue)
                .add_modifier(Modifier::BOLD),
        ),
        3 => (
            "  ▸ ".to_string(),
            Style::default()
                .fg(Color::LightBlue)
                .add_modifier(Modifier::BOLD),
        ),
        _ => (
            "    · ".to_string(),
            Style::default()
                .fg(Color::Gray)
                .add_modifier(Modifier::BOLD),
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
        style = style.fg(Color::DarkGray);
    }
    style
}

// ---------------------------------------------------------------------------
// Unit tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::style::{Color, Modifier};

    fn first_span<'a>(lines: &'a [Line<'static>], line_idx: usize) -> &'a Span<'static> {
        &lines[line_idx].spans[0]
    }

    #[test]
    fn test_empty_input() {
        let lines = render("");
        assert!(lines.is_empty(), "empty input should produce no lines");
    }

    #[test]
    fn test_h1_bold_cyan() {
        let lines = render("# Hello");
        assert!(!lines.is_empty());
        // First span is the prefix "█ " styled Bold+Cyan
        let span = first_span(&lines, 0);
        assert!(
            span.style.add_modifier.contains(Modifier::BOLD),
            "H1 prefix should be bold"
        );
        assert_eq!(span.style.fg, Some(Color::Cyan), "H1 should be cyan");
    }

    #[test]
    fn test_h2_bold_blue() {
        let lines = render("## World");
        assert!(!lines.is_empty());
        let span = first_span(&lines, 0);
        assert!(span.style.add_modifier.contains(Modifier::BOLD));
        assert_eq!(span.style.fg, Some(Color::Blue));
        assert!(span.content.contains('▌'));
    }

    #[test]
    fn test_h3_prefix() {
        let lines = render("### Section");
        assert!(!lines.is_empty());
        let span = first_span(&lines, 0);
        assert!(span.content.contains('▸'));
        assert_eq!(span.style.fg, Some(Color::LightBlue));
    }

    #[test]
    fn test_h4_gray() {
        let lines = render("#### Sub");
        assert!(!lines.is_empty());
        let span = first_span(&lines, 0);
        assert_eq!(span.style.fg, Some(Color::Gray));
        assert!(span.content.contains('·'));
    }

    #[test]
    fn test_bold_modifier() {
        let lines = render("**bold text**");
        assert!(!lines.is_empty());
        // Find a span that is not the plain text prefix
        let bold_span = lines[0]
            .spans
            .iter()
            .find(|s| s.style.add_modifier.contains(Modifier::BOLD));
        assert!(bold_span.is_some(), "should have a bold span");
    }

    #[test]
    fn test_italic_modifier() {
        let lines = render("*italic text*");
        assert!(!lines.is_empty());
        let italic_span = lines[0]
            .spans
            .iter()
            .find(|s| s.style.add_modifier.contains(Modifier::ITALIC));
        assert!(italic_span.is_some(), "should have an italic span");
    }

    #[test]
    fn test_strikethrough_modifier() {
        let lines = render("~~struck~~");
        assert!(!lines.is_empty());
        let span = lines[0]
            .spans
            .iter()
            .find(|s| s.style.add_modifier.contains(Modifier::CROSSED_OUT));
        assert!(span.is_some(), "should have a crossed-out span");
    }

    #[test]
    fn test_inline_code_yellow() {
        let lines = render("Use `cargo build` here");
        assert!(!lines.is_empty());
        let code_span = lines[0]
            .spans
            .iter()
            .find(|s| s.style.fg == Some(Color::Yellow));
        assert!(code_span.is_some(), "inline code should be yellow fg");
        let span = code_span.unwrap();
        assert_eq!(span.style.bg, Some(Color::DarkGray));
        assert!(span.content.contains("cargo build"));
    }

    #[test]
    fn test_thematic_break() {
        let lines = render("---");
        assert!(!lines.is_empty());
        let line = &lines[0];
        assert!(!line.spans.is_empty());
        let span = &line.spans[0];
        assert_eq!(span.style.fg, Some(Color::DarkGray));
        assert!(span.content.contains('─'));
        assert_eq!(
            span.content.chars().count(),
            60,
            "thematic break should be 60 ─ chars"
        );
    }

    #[test]
    fn test_code_block_bordered() {
        let md = "```\nfn main() {}\n```";
        let lines = render(md);
        assert!(lines.len() >= 3, "code block needs top border, content, bottom border");
        // First line is top border
        let top = &lines[0].spans[0];
        assert!(top.content.contains('┌'), "top border missing");
        assert_eq!(top.style.fg, Some(Color::DarkGray));
        // Last line is bottom border
        let bot = &lines[lines.len() - 1].spans[0];
        assert!(bot.content.contains('└'), "bottom border missing");
        // Content line should be green
        let content = &lines[1].spans[0];
        assert_eq!(content.style.fg, Some(Color::Green));
        assert!(content.content.contains("fn main()"));
    }

    #[test]
    fn test_paragraphs_separated() {
        let md = "First paragraph\n\nSecond paragraph";
        let lines = render(md);
        assert!(
            lines.len() >= 2,
            "two paragraphs should produce at least two lines"
        );
        let texts: Vec<String> = lines
            .iter()
            .map(|l| l.spans.iter().map(|s| s.content.as_ref()).collect::<String>())
            .collect();
        assert!(
            texts.iter().any(|t| t.contains("First")),
            "first paragraph missing"
        );
        assert!(
            texts.iter().any(|t| t.contains("Second")),
            "second paragraph missing"
        );
    }

    #[test]
    fn test_blockquote_prefix() {
        let lines = render("> quoted");
        assert!(!lines.is_empty());
        let first_span_content = &lines[0].spans[0].content;
        assert_eq!(first_span_content.as_ref(), "│ ");
    }

    #[test]
    fn test_bullet_list_prefix() {
        let lines = render("- item one\n- item two");
        assert!(lines.len() >= 2);
        let first_content = &lines[0].spans[0].content;
        assert!(first_content.contains('•'), "bullet list should use • prefix");
    }

    #[test]
    fn test_ordered_list_prefix() {
        let lines = render("1. first\n2. second");
        assert!(lines.len() >= 2);
        let first_content = &lines[0].spans[0].content;
        assert!(first_content.contains("1."), "ordered list should number items");
        let second_content = &lines[1].spans[0].content;
        assert!(second_content.contains("2."));
    }

    #[test]
    fn test_link_blue_underline() {
        let lines = render("[click here](https://example.com)");
        assert!(!lines.is_empty());
        let link_span = lines[0]
            .spans
            .iter()
            .find(|s| s.style.fg == Some(Color::Blue));
        assert!(link_span.is_some(), "link text should be blue");
        let span = link_span.unwrap();
        assert!(
            span.style.add_modifier.contains(Modifier::UNDERLINED),
            "link should be underlined"
        );
    }

    #[test]
    fn test_image_alt_text() {
        let lines = render("![alt text](image.png)");
        assert!(!lines.is_empty());
        let img_span = lines[0]
            .spans
            .iter()
            .find(|s| s.content.contains("[img:"));
        assert!(img_span.is_some(), "image should render as [img: ...]");
    }
}
