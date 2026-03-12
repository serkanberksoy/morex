use regex::Regex;
use ratatui::{
    layout::{Constraint, Direction, Layout},
    style::{Color, Modifier, Style},
    text::{Line, Span, Text},
    widgets::Paragraph,
    Frame,
};

use crate::app::{App, Mode};

pub fn draw(frame: &mut Frame, app: &App) {
    let size = frame.area();
    if size.height < 2 {
        return;
    }

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Min(1),    // content area
            Constraint::Length(1), // status bar
        ])
        .split(size);

    draw_content(frame, app, chunks[0]);
    draw_status(frame, app, chunks[1]);
}

/// Build highlighted spans for a line using a compiled regex.
fn highlight_spans_with(re: &Regex, line: &str) -> Vec<Span<'static>> {
    let highlight_style = Style::default()
        .bg(Color::Yellow)
        .fg(Color::Black)
        .add_modifier(Modifier::BOLD);

    let mut spans: Vec<Span<'static>> = Vec::new();
    let mut pos = 0;

    for m in re.find_iter(line) {
        if pos < m.start() {
            spans.push(Span::raw(line[pos..m.start()].to_string()));
        }
        spans.push(Span::styled(line[m.start()..m.end()].to_string(), highlight_style));
        pos = m.end();
    }

    if pos < line.len() {
        spans.push(Span::raw(line[pos..].to_string()));
    }

    if spans.is_empty() {
        spans.push(Span::raw(line.to_string()));
    }

    spans
}

fn build_content_lines(app: &App, height: usize) -> Vec<Line<'static>> {
    // When in markdown mode, use the pre-rendered cache (populated before draw).
    if app.is_markdown {
        if let Some(ref cache) = app.markdown_cache {
            // T-57: the cache may be a partial window starting at markdown_cache_start.
            // Compute an offset relative to that window so we never slice past its end.
            let cache_start = app.markdown_cache_start;
            let offset = app.top_line.saturating_sub(cache_start).min(cache.len());
            let end = (offset + height).min(cache.len());
            return cache[offset..end].to_vec();
        }
    }

    let buffer = app.current_buffer();
    let total = buffer.lines.len();
    let start = app.top_line;
    let end = (start + height).min(total);

    // Live preview: compile search_input while the user is typing.
    // Falls back to the committed search pattern in Normal mode.
    let live_re: Option<Regex> = if app.mode == Mode::Search && !app.search_input.is_empty() {
        Regex::new(&app.search_input).ok()
    } else {
        None
    };

    let mut lines: Vec<Line<'static>> = Vec::with_capacity(end.saturating_sub(start));

    for line_idx in start..end {
        let line_str = &buffer.lines[line_idx];

        if let Some(ref re) = live_re {
            // Live highlight: show matches as the user types
            if re.is_match(line_str) {
                lines.push(Line::from(highlight_spans_with(re, line_str)));
            } else {
                lines.push(Line::raw(line_str.clone()));
            }
        } else if app.search.has_pattern() && app.search.matches_on_line(line_idx) {
            // Committed pattern highlight (after Enter)
            let spans_info = app.search.highlight_line(line_str, line_idx);
            let spans: Vec<Span<'static>> = spans_info
                .into_iter()
                .map(|(range, is_match)| {
                    let text = line_str[range].to_string();
                    if is_match {
                        Span::styled(
                            text,
                            Style::default()
                                .bg(Color::Yellow)
                                .fg(Color::Black)
                                .add_modifier(Modifier::BOLD),
                        )
                    } else {
                        Span::raw(text)
                    }
                })
                .collect();
            lines.push(Line::from(spans));
        } else {
            lines.push(Line::raw(line_str.clone()))
        }
    }

    lines
}

fn draw_content(frame: &mut Frame, app: &App, area: ratatui::layout::Rect) {
    let lines = build_content_lines(app, area.height as usize);
    let content = Paragraph::new(Text::from(lines));
    frame.render_widget(content, area);
}

fn draw_status(frame: &mut Frame, app: &App, area: ratatui::layout::Rect) {
    let status_style = Style::default()
        .bg(Color::DarkGray)
        .fg(Color::White)
        .add_modifier(Modifier::BOLD);

    let text = match &app.mode {
        Mode::Search => {
            format!("/{}_", app.search_input)
        }
        Mode::Command => {
            format!(":{}_", app.command_input)
        }
        Mode::Normal => {
            if let Some(msg) = &app.status_msg {
                msg.clone()
            } else {
                let name = app.current_buffer().name();
                let total = app.current_buffer().lines.len();
                let current_line = app.top_line + 1;
                let pct = if total == 0 {
                    100u64
                } else {
                    let bottom = (app.top_line + app.viewport_height).min(total);
                    ((bottom as u64) * 100 / total as u64).min(100)
                };

                if app.buffers.len() > 1 {
                    format!(
                        "[{}/{}] {}  Line {}/{}  ({}%)",
                        app.file_idx + 1,
                        app.buffers.len(),
                        name,
                        current_line,
                        total,
                        pct,
                    )
                } else {
                    format!("{}  Line {}/{}  ({}%)", name, current_line, total, pct)
                }
            }
        }
    };

    let status = Paragraph::new(text).style(status_style);
    frame.render_widget(status, area);
}
