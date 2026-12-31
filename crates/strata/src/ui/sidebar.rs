//! Sidebar: quiet section headings, places with the current one marked, and
//! disks with a small usage meter.

use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;
use ratatui::Frame;
use strata_core::nas::Reachability;
use unicode_width::UnicodeWidthStr;

use super::{bar, block, highlight, list_row, scrollbar, tag_color, truncate};
use crate::app::browse::sidebar::SidebarItem;
use crate::app::{App, Focus};

/// Columns of a disk's usage meter.
const METER: usize = 6;

pub fn draw(frame: &mut Frame, app: &mut App, area: Rect) {
    let focused = app.focus == Focus::Sidebar && app.overlay.is_none();
    let b = block(&app.theme, app.border, "", focused);
    let inner = b.inner(area);
    frame.render_widget(b, area);
    app.layout.sidebar = Some(area);
    if inner.height == 0 {
        return;
    }

    let icons_on = app.config.general.icons;
    let list = inner;

    let height = list.height as usize;
    let sb = &mut app.sidebar;
    if sb.cursor < sb.offset {
        sb.offset = sb.cursor;
    } else if sb.cursor >= sb.offset + height {
        sb.offset = sb.cursor + 1 - height;
    }
    let theme = &app.theme;
    let width = list.width as usize;
    let active_dir = app.panels[app.active].vfs.is_local().then(|| app.panels[app.active].cwd.clone());
    let icon = |nerd: &'static str, plain: &'static str| if icons_on { nerd } else { plain };

    let lines: Vec<Line> = sb
        .items
        .iter()
        .enumerate()
        .skip(sb.offset)
        .take(height)
        .map(|(i, item)| {
            let is_cursor = i == sb.cursor && focused;
            let here = match item {
                SidebarItem::Place { path, .. } | SidebarItem::Pinned(path) => active_dir.as_ref() == Some(path),
                _ => false,
            };
            let cursor =
                Span::styled(if is_cursor || here { "▌ " } else { "  " }, Style::default().fg(theme.palette.accent));
            let mut style = Style::default().fg(theme.fg);
            if is_cursor {
                style = style.add_modifier(Modifier::BOLD);
            }
            match item {
                SidebarItem::Spacer => Line::default(),
                SidebarItem::Header(h) => {
                    Line::styled(format!(" {h}"), Style::default().fg(theme.muted).add_modifier(Modifier::BOLD))
                }
                SidebarItem::Place { label, icon: nerd, .. } => {
                    let s = if here { style.fg(theme.palette.accent) } else { style };
                    Line::from(vec![
                        cursor,
                        Span::styled(truncate(&format!("{} {label}", icon(nerd, "")), width - 2), s),
                    ])
                }
                SidebarItem::Pinned(path) => {
                    let name = path
                        .file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_else(|| path.display().to_string());
                    let s = if here { style.fg(theme.palette.accent) } else { style };
                    Line::from(vec![cursor, Span::styled(truncate(&name, width - 2), s)])
                }
                SidebarItem::Disk { label, ratio, network, removable, .. } => {
                    let pct = format!("{:>3.0}%", ratio * 100.0);
                    let glyph = match (network, removable) {
                        (true, _) => icon("\u{f0c2} ", "~ "),
                        (false, true) => icon("\u{f052} ", "⏏ "),
                        (false, false) => icon("\u{f0a0} ", ""),
                    };
                    let room = width.saturating_sub(2 + glyph.width() + pct.width() + 1);
                    // The meter gives way to long names.
                    let meter_w = if label.width() + 1 + METER <= room { METER } else { 0 };
                    let name_w = room.saturating_sub(meter_w);
                    let (done, rest) = bar(*ratio, meter_w);
                    Line::from(vec![
                        cursor,
                        Span::styled(glyph, Style::default().fg(theme.muted)),
                        Span::styled(format!("{:<name_w$}", truncate(label, name_w)), style),
                        Span::styled(done, Style::default().fg(theme.level(*ratio))),
                        Span::styled(rest, Style::default().fg(theme.border)),
                        Span::styled(format!(" {pct}"), Style::default().fg(theme.muted)),
                    ])
                }
                SidebarItem::Connection(name) => {
                    let (dot, color) = match app.nas.statuses.get(name) {
                        _ if app.nas.sessions.contains_key(name) => ("●", theme.success),
                        Some(s) if s.mounted.is_some() => ("●", theme.success),
                        Some(s) if matches!(s.reach, Reachability::Up { .. }) => ("●", theme.info),
                        Some(_) => ("●", theme.error),
                        None => ("○", theme.muted),
                    };
                    Line::from(vec![
                        cursor,
                        Span::styled(format!("{dot} "), Style::default().fg(color)),
                        Span::styled(truncate(name, width.saturating_sub(4)), style),
                    ])
                }
                SidebarItem::Tag { name, count } => {
                    let count = format!(" {count}");
                    let name_w = width.saturating_sub(4 + count.width());
                    Line::from(vec![
                        cursor,
                        Span::styled("● ", Style::default().fg(tag_color(name, theme))),
                        Span::styled(format!("{:<name_w$}", truncate(name, name_w)), style),
                        Span::styled(count, Style::default().fg(theme.muted)),
                    ])
                }
            }
        })
        .collect();
    let (cursor, offset, total) = (sb.cursor, sb.offset, sb.items.len());
    frame.render_widget(Paragraph::new(lines), list);
    if let Some(row) = list_row(list, cursor, offset).filter(|_| focused) {
        highlight(frame, row, theme.cursor_bg);
    }
    scrollbar(frame, theme, area.right() - 1, list, total, offset);
}
