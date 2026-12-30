//! Rendering. Every function here reads the [`App`]; the only state it
//! writes back is layout information (scroll offsets, hit-test areas).

mod connections;
mod dashboard;
mod docker;
mod footer;
mod icons;
mod panels;
mod popup;
mod preview;
mod sidebar;
mod status;
mod usage;

use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::symbols::border;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Paragraph};
use ratatui::Frame;
use strata_config::{BorderStyle, General, Theme};
use unicode_width::UnicodeWidthStr;

use crate::app::{App, Focus, View};

pub fn draw(frame: &mut Frame, app: &mut App) {
    let area = frame.area();
    frame.render_widget(Block::default().style(Style::default().bg(app.theme.bg).fg(app.theme.fg)), area);

    let show_footer = app.config.general.footer && area.height >= 24 && app.view == View::Files;
    let [top, main, footer, bottom] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Min(5),
        Constraint::Length(if show_footer { footer::height(app) } else { 0 }),
        Constraint::Length(1),
    ])
    .areas(area);

    app.layout = Default::default();
    app.layout.top = status::top_bar(frame, app, top);
    match app.view {
        View::Files => draw_files(frame, app, main),
        View::Dashboard => dashboard::draw(frame, app, main),
        View::Docker => docker::draw(frame, app, main),
        View::Connections => connections::draw(frame, app, main),
        View::Usage => usage::draw(frame, app, main),
    }
    if show_footer {
        footer::draw(frame, app, footer);
    }
    status::bottom_bar(frame, app, bottom);
    popup::draw(frame, app, area);
}

fn draw_files(frame: &mut Frame, app: &mut App, area: Rect) {
    let general = &app.config.general;
    let show_sidebar = general.sidebar && general.sidebar_width > 0 && area.width >= 90;
    // Keys must not drive a sidebar that is hidden (toggled off, or the
    // terminal is too narrow).
    if !show_sidebar && app.focus == crate::app::Focus::Sidebar {
        app.focus = crate::app::Focus::Panels;
    }
    let show_preview = general.preview && area.width >= 70;
    let plugin_panels = app.visible_plugin_panels().len() as u16;
    let plugin_width = if area.width >= 120 { 32 * plugin_panels } else { 0 };

    let mut constraints = Vec::new();
    if show_sidebar {
        constraints.push(Constraint::Length(general.sidebar_width.clamp(12, 60)));
    }
    constraints.push(Constraint::Min(20));
    if show_preview {
        let percent = match general.preview_width {
            0 if app.panels.len() > 2 => 28,
            0 => 34,
            p => p.clamp(10, 80),
        };
        constraints.push(Constraint::Percentage(percent));
    }
    if plugin_width > 0 {
        constraints.push(Constraint::Length(plugin_width));
    }
    let columns = Layout::horizontal(constraints).split(area);
    let mut i = 0;
    if show_sidebar {
        sidebar::draw(frame, app, columns[i]);
        i += 1;
    }
    panels::draw(frame, app, columns[i]);
    i += 1;
    if show_preview {
        preview::draw(frame, app, columns[i]);
        i += 1;
    }
    if plugin_width > 0 {
        draw_plugin_panels(frame, app, columns[i]);
    }
}

fn draw_plugin_panels(frame: &mut Frame, app: &App, area: Rect) {
    let panels = app.visible_plugin_panels();
    let cols = Layout::horizontal(vec![Constraint::Ratio(1, panels.len() as u32); panels.len()]).split(area);
    for ((title, lines), rect) in panels.into_iter().zip(cols.iter()) {
        let block = block(&app.theme, app.border, &title, false);
        let text: Vec<Line> = lines.iter().map(|l| Line::raw(l.clone())).collect();
        frame.render_widget(Paragraph::new(text).block(block).style(Style::default().fg(app.theme.fg)), *rect);
    }
}

/// The border characters: the `border` preset with any `border_chars`
/// overrides. Returns the names of overrides that are not one column wide.
pub fn border_set(general: &General) -> (border::Set<'static>, Vec<&'static str>) {
    let mut set = match general.border {
        BorderStyle::Plain => border::PLAIN,
        BorderStyle::Rounded => border::ROUNDED,
        BorderStyle::Double => border::DOUBLE,
        BorderStyle::Thick => border::THICK,
    };
    let c = &general.border_chars;
    let mut invalid = Vec::new();
    let overrides = [
        ("top", &c.top, &mut set.horizontal_top),
        ("bottom", &c.bottom, &mut set.horizontal_bottom),
        ("left", &c.left, &mut set.vertical_left),
        ("right", &c.right, &mut set.vertical_right),
        ("top_left", &c.top_left, &mut set.top_left),
        ("top_right", &c.top_right, &mut set.top_right),
        ("bottom_left", &c.bottom_left, &mut set.bottom_left),
        ("bottom_right", &c.bottom_right, &mut set.bottom_right),
    ];
    for (name, value, slot) in overrides {
        match value {
            // Config is read once, so the few leaked bytes live as long as the app anyway.
            Some(v) if v.width() == 1 => *slot = Box::leak(v.clone().into_boxed_str()),
            Some(_) => invalid.push(name),
            None => {}
        }
    }
    (set, invalid)
}

/// A bordered block in the theme's style.
pub fn block<'a>(theme: &Theme, border_set: border::Set<'static>, title: &str, focused: bool) -> Block<'a> {
    let color = if focused { theme.border_focus } else { theme.border };
    let title_style = if focused {
        Style::default().fg(theme.title).add_modifier(Modifier::BOLD)
    } else {
        Style::default().fg(theme.muted)
    };
    let block = Block::default()
        .borders(Borders::ALL)
        .border_set(border_set)
        .border_style(Style::default().fg(color))
        .style(Style::default().bg(theme.bg));
    if title.is_empty() {
        block
    } else {
        block.title(Span::styled(format!(" {title} "), title_style))
    }
}

/// Colour of a tag: its own for colour names, the accent for the rest.
pub fn tag_color(tag: &str, theme: &Theme) -> Color {
    let p = &theme.palette;
    match tag {
        "red" => p.red,
        "orange" => p.orange,
        "yellow" => p.yellow,
        "green" => p.green,
        "blue" => p.blue,
        "purple" => p.purple,
        "gray" => p.muted,
        _ => p.accent,
    }
}

pub fn panels_focused(app: &App) -> bool {
    app.focus == Focus::Panels && app.overlay.is_none()
}

/// Truncates to `width` columns with an ellipsis.
pub fn truncate(s: &str, width: usize) -> String {
    if s.width() <= width {
        return s.to_string();
    }
    if width == 0 {
        return String::new();
    }
    let mut out = String::new();
    let mut used = 0;
    for c in s.chars() {
        let w = unicode_width::UnicodeWidthChar::width(c).unwrap_or(0);
        if used + w + 1 > width {
            break;
        }
        out.push(c);
        used += w;
    }
    out.push('…');
    out
}

/// Truncates from the left: `…/code/strata`.
pub fn truncate_left(s: &str, width: usize) -> String {
    if s.width() <= width {
        return s.to_string();
    }
    let mut out: Vec<char> = Vec::new();
    let mut used = 1;
    for c in s.chars().rev() {
        let w = unicode_width::UnicodeWidthChar::width(c).unwrap_or(0);
        if used + w > width {
            break;
        }
        out.push(c);
        used += w;
    }
    out.push('…');
    out.into_iter().rev().collect()
}

/// Paints a full-width background over a row that is already drawn.
pub fn highlight(frame: &mut Frame, row: Rect, bg: Color) {
    frame.buffer_mut().set_style(row, Style::default().bg(bg));
}

/// Row `index` of a list that starts at `offset`, when it is on screen.
pub fn list_row(list: Rect, index: usize, offset: usize) -> Option<Rect> {
    let row = index.checked_sub(offset).filter(|&r| r < list.height as usize)?;
    Some(Rect { y: list.y + row as u16, height: 1, ..list })
}

/// Draws a scroll thumb over a box's right border when `total` rows don't
/// fit. `list` is the area the rows are in, next to that border.
pub fn scrollbar(frame: &mut Frame, theme: &Theme, border_x: u16, list: Rect, total: usize, offset: usize) {
    let height = list.height as usize;
    let Some((start, len)) = scroll_thumb(height, total, offset) else { return };
    let buf = frame.buffer_mut();
    for y in start..start + len {
        if let Some(cell) = buf.cell_mut((border_x, list.y + y as u16)) {
            cell.set_symbol("┃").set_fg(theme.muted);
        }
    }
}

/// Start and length of the scroll thumb, `None` when everything fits.
fn scroll_thumb(height: usize, total: usize, offset: usize) -> Option<(usize, usize)> {
    if height == 0 || total <= height {
        return None;
    }
    let len = (height * height / total).max(1);
    let last = total - height;
    Some(((height - len) * offset.min(last) / last, len))
}

/// `key label` pairs for a hint line, as many as fit in `width`.
pub fn key_hints(theme: &Theme, hints: &[(&str, &str)], width: usize) -> Vec<Span<'static>> {
    let mut spans = Vec::new();
    let mut used = 1;
    for (key, label) in hints {
        used += key.width() + label.width() + 3;
        if used > width {
            break;
        }
        spans.push(Span::styled(format!(" {key}"), Style::default().fg(theme.fg).add_modifier(Modifier::BOLD)));
        spans.push(Span::styled(format!(" {label} "), Style::default().fg(theme.muted)));
    }
    spans
}

/// Fades what is already drawn, so a dialog on top of it stands out.
pub fn dim(frame: &mut Frame, theme: &Theme) {
    let fade = |c: Color| match (c, theme.palette.bg) {
        (Color::Rgb(r, g, b), Color::Rgb(r2, g2, b2)) => {
            let mix = |a: u8, b: u8| ((a as u16 * 2 + b as u16 * 3) / 5) as u8;
            Color::Rgb(mix(r, r2), mix(g, g2), mix(b, b2))
        }
        (c, _) => c,
    };
    for cell in &mut frame.buffer_mut().content {
        // Terminal image protocols keep data in the cell, even in its colour.
        if cell.symbol().contains(['\u{1b}', '\u{10eeee}']) {
            continue;
        }
        cell.fg = fade(cell.fg);
        cell.bg = fade(cell.bg);
    }
}

/// A progress bar whose filled part fades from `from` to `to`.
pub fn gradient_bar(ratio: f64, width: usize, from: Color, to: Color, empty: Color) -> Vec<Span<'static>> {
    let filled = (ratio.clamp(0.0, 1.0) * width as f64).round() as usize;
    let mix = |a: u8, b: u8, t: f64| (a as f64 + (b as f64 - a as f64) * t).round() as u8;
    (0..width)
        .map(|i| {
            if i >= filled {
                return Span::styled("━", Style::default().fg(empty));
            }
            let t = if width > 1 { i as f64 / (width - 1) as f64 } else { 0.0 };
            let color = match (from, to) {
                (Color::Rgb(r1, g1, b1), Color::Rgb(r2, g2, b2)) => {
                    Color::Rgb(mix(r1, r2, t), mix(g1, g2, t), mix(b1, b2, t))
                }
                _ => from,
            };
            Span::styled("━", Style::default().fg(color))
        })
        .collect()
}

/// Pads or truncates to exactly `width` columns.
pub fn fit(s: &str, width: usize) -> String {
    let t = truncate(s, width);
    let pad = width.saturating_sub(t.width());
    format!("{t}{}", " ".repeat(pad))
}

/// The filled and empty parts of a slim meter like `━━━━╸━━━`, which stays
/// separate from the rows above and below it.
pub fn bar(ratio: f64, width: usize) -> (String, String) {
    let ratio = ratio.clamp(0.0, 1.0);
    let filled = ratio * width as f64;
    let full = filled.floor() as usize;
    let mut done = "━".repeat(full);
    if full < width && filled - full as f64 >= 0.5 {
        done.push('╸');
    }
    let rest = width.saturating_sub(done.chars().count());
    (done, "━".repeat(rest))
}

pub fn centered(area: Rect, width: u16, height: u16) -> Rect {
    let w = width.min(area.width.saturating_sub(2));
    let h = height.min(area.height.saturating_sub(2));
    Rect::new(area.x + (area.width - w) / 2, area.y + (area.height - h) / 2, w, h)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_helpers() {
        assert_eq!(truncate("hello world", 6), "hello…");
        assert_eq!(truncate_left("/home/me/code/strata", 10), "…de/strata");
        assert_eq!(gradient_bar(0.5, 4, Color::Red, Color::Blue, Color::Gray).len(), 4);
        assert_eq!(fit("ab", 4), "ab  ");
        assert_eq!(bar(0.5, 4), ("━━".to_string(), "━━".to_string()));
        assert_eq!(bar(1.0, 3).0, "━━━");
        assert_eq!(bar(0.5, 3).0, "━╸");
    }

    #[test]
    fn scroll_thumb_tracks_the_offset() {
        assert_eq!(scroll_thumb(10, 10, 0), None, "everything fits");
        assert_eq!(scroll_thumb(0, 5, 0), None);
        assert_eq!(scroll_thumb(10, 20, 0), Some((0, 5)));
        assert_eq!(scroll_thumb(10, 20, 10), Some((5, 5)), "the end touches the bottom");
        assert_eq!(scroll_thumb(10, 20, 99), Some((5, 5)));
        assert_eq!(scroll_thumb(4, 1000, 0), Some((0, 1)));
    }

    #[test]
    fn hints_stop_before_the_edge() {
        let theme = strata_config::theme::builtin().remove(0);
        assert_eq!(key_hints(&theme, &[("a", "add"), ("q", "quit")], 80).len(), 4);
        assert_eq!(key_hints(&theme, &[("a", "add"), ("q", "quit")], 10).len(), 2);
        assert!(key_hints(&theme, &[("a", "add")], 3).is_empty());
    }

    #[test]
    fn border_overrides() {
        let mut general = General::default();
        general.border_chars.top_left = Some("+".into());
        general.border_chars.top = Some("==".into());
        let (set, invalid) = border_set(&general);
        assert_eq!(set.top_left, "+");
        assert_eq!(set.horizontal_top, border::ROUNDED.horizontal_top);
        assert_eq!(set.top_right, "╮");
        assert_eq!(invalid, ["top"]);
    }
}
