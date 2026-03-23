use md_tui::nodes::root::Component;
use md_tui::parser::parse_markdown;
use ratatui::layout::{Constraint, Direction, Layout, Margin};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, List, ListItem, Paragraph};
use ratatui::Frame;

use crate::state::{AppState, FocusPanel, Mode};

pub fn render(frame: &mut Frame<'_>, app: &mut AppState) {
    match app.mode {
        Mode::Doc => render_doc(frame, app),
        Mode::Normal | Mode::Search => render_list(frame, app),
    }
}

fn render_list(frame: &mut Frame<'_>, app: &mut AppState) {
    let layout = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3),
            Constraint::Min(5),
            Constraint::Length(2),
        ])
        .split(frame.area());
    let body = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(45), Constraint::Percentage(55)])
        .split(layout[1]);
    app.preview_render_width = body[1].width;

    let query_block = Paragraph::new(app.query.as_str())
        .block(
            Block::default().borders(Borders::ALL).title(match app.mode {
                Mode::Search => "搜索 / (编辑中)",
                _ => "搜索 /",
            }),
        )
        .style(if app.mode == Mode::Search {
            Style::default().add_modifier(Modifier::BOLD)
        } else {
            Style::default()
        });
    frame.render_widget(query_block, layout[0]);

    let rows: Vec<ListItem<'_>> = app
        .filtered
        .iter()
        .enumerate()
        .filter_map(|(i, idx)| app.items.get(*idx).map(|item| (i, item)))
        .map(|(i, item)| {
            let prefix = if i == app.selected { ">" } else { " " };
            let mut spans = vec![
                Span::raw(format!("{prefix} ")),
                Span::styled(
                    format!("{:<18}", item.n),
                    Style::default().add_modifier(Modifier::BOLD),
                ),
                Span::raw(" "),
            ];
            spans.extend(highlight_spans(&item.d, &app.query));
            let line = Line::from(spans);
            ListItem::new(line)
        })
        .collect();
    let list = List::new(rows).block(
        Block::default()
            .borders(Borders::ALL)
            .title(format!(
                "命令列表 ({} 项){}",
                app.filtered.len(),
                if app.focus == FocusPanel::List {
                    " [焦点]"
                } else {
                    ""
                }
            ))
            .border_style(if app.focus == FocusPanel::List {
                Style::default().fg(Color::Yellow)
            } else {
                Style::default()
            }),
    );
    frame.render_widget(list, body[0]);

    let preview_block = Block::default()
        .borders(Borders::ALL)
        .title(format!(
            "{}{}",
            app.preview_title,
            if app.focus == FocusPanel::Preview {
                " [焦点]"
            } else {
                ""
            }
        ))
        .border_style(if app.focus == FocusPanel::Preview {
            Style::default().fg(Color::Yellow)
        } else {
            Style::default()
        });
    frame.render_widget(preview_block, body[1]);
    let preview_inner = body[1].inner(Margin {
        vertical: 1,
        horizontal: 1,
    });
    if !preview_inner.is_empty() {
        let mut md = parse_markdown(
            Some(app.preview_title.as_str()),
            &app.preview_content,
            preview_inner.width.saturating_sub(1),
        );
        if !app.query.trim().is_empty() {
            md.find_and_mark(app.query.trim());
        }
        md.set_scroll(app.preview_scroll);
        render_md_components(frame, preview_inner, &mut md);
    }

    let status = Paragraph::new(app.status.as_str())
        .block(Block::default().borders(Borders::ALL).title("状态"));
    frame.render_widget(status, layout[2]);
}

fn render_doc(frame: &mut Frame<'_>, app: &mut AppState) {
    app.doc_render_width = frame.area().width;
    let block = Block::default()
        .borders(Borders::ALL)
        .title(app.doc_title.as_str());
    frame.render_widget(block, frame.area());
    let inner = frame.area().inner(Margin {
        vertical: 1,
        horizontal: 1,
    });
    if inner.is_empty() {
        return;
    }
    let mut md = parse_markdown(
        Some(app.doc_title.as_str()),
        &app.doc_content,
        inner.width.saturating_sub(1),
    );
    if !app.query.trim().is_empty() {
        md.find_and_mark(app.query.trim());
    }
    md.set_scroll(app.doc_scroll);
    render_md_components(frame, inner, &mut md);
}

fn highlight_spans<'a>(text: &'a str, query: &str) -> Vec<Span<'a>> {
    if query.trim().is_empty() {
        return vec![Span::raw(text)];
    }
    let text_lower = text.to_lowercase();
    let query_lower = query.to_lowercase();
    if !text_lower.contains(&query_lower) {
        return vec![Span::raw(text)];
    }
    let mut out = Vec::new();
    let mut cursor = 0usize;
    while let Some(pos) = text_lower[cursor..].find(&query_lower) {
        let abs = cursor + pos;
        if abs > cursor {
            out.push(Span::raw(&text[cursor..abs]));
        }
        let end = abs + query_lower.len();
        out.push(Span::styled(
            &text[abs..end],
            Style::default()
                .fg(Color::Black)
                .bg(Color::Yellow)
                .add_modifier(Modifier::BOLD),
        ));
        cursor = end;
    }
    if cursor < text.len() {
        out.push(Span::raw(&text[cursor..]));
    }
    out
}

fn render_md_components(
    frame: &mut Frame<'_>,
    area: ratatui::layout::Rect,
    md: &mut md_tui::nodes::root::ComponentRoot,
) {
    for child in md.children_mut() {
        if let Component::TextComponent(comp) = child {
            if comp.y_offset().saturating_sub(comp.scroll_offset()) >= area.height
                || (comp.y_offset() + comp.height()).saturating_sub(comp.scroll_offset()) == 0
            {
                continue;
            }
            frame.render_widget(comp.clone(), area);
        }
    }
}
