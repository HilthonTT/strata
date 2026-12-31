//! Top bar (views, plugin segments) and bottom status line.

use chrono::Local;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;
use ratatui::Frame;
use strata_config::keymap::format_sequence;
use strata_config::Action;
use strata_core::ops::TransferMode;
use strata_core::util::human_size;
use strata_plugin::Level;
use unicode_width::UnicodeWidthStr;

use super::{key_hints, truncate};
use crate::app::input::mouse::{TopHit, TopTarget};
use crate::app::{App, Focus, View};

/// Draws the top bar and returns where its views and tabs are, for clicks.
pub fn top_bar(frame: &mut Frame, app: &App, area: Rect) -> Vec<TopHit> {
    let theme = &app.theme;
    let bar_bg = theme.surface;
    let mut left = vec![Span::styled(
        " ◆ strata ",
        Style::default().bg(theme.palette.accent).fg(theme.palette.bg).add_modifier(Modifier::BOLD),
    )];
    let mut hits = Vec::new();
    // Records the span about to be pushed as a click target.
    let mut hit = |left: &[Span], text: &str, target: TopTarget| {
        let x = area.x + left.iter().map(|s| s.content.width()).sum::<usize>() as u16;
        hits.push(TopHit { x: (x, x + text.width() as u16), target });
    };
    for (i, view) in View::ALL.iter().enumerate() {
        let active = *view == app.view;
        let (bg, title) = if active {
            (theme.cursor_bg, Style::default().fg(theme.fg).add_modifier(Modifier::BOLD))
        } else {
            (bar_bg, Style::default().fg(theme.muted))
        };
        let (number, name) = (format!(" {} ", i + 1), format!("{} ", view.title()));
        hit(&left, &format!("{number}{name}"), TopTarget::View(*view));
        let number_color = if active { theme.palette.accent } else { theme.muted };
        left.push(Span::styled(number, Style::default().fg(number_color).bg(bg)));
        left.push(Span::styled(name, title.bg(bg)));
    }
    let titles = app.tab_titles();
    if titles.len() > 1 {
        left.push(Span::styled(" │", Style::default().fg(theme.border).bg(bar_bg)));
        for (i, title) in titles.iter().enumerate() {
            let style = if i == app.tab {
                Style::default().fg(theme.palette.bg).bg(theme.palette.blue).add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(theme.muted).bg(bar_bg)
            };
            let text = format!(" {}:{} ", i + 1, super::truncate(title, 16));
            hit(&left, &text, TopTarget::Tab(i));
            left.push(Span::styled(text, style));
        }
    }

    let mut right: Vec<String> = app.plugin_status.clone();
    let running = app.jobs.running();
    if running > 0 {
        right.push(format!("⟳ {running} job{}", if running == 1 { "" } else { "s" }));
    }
    let mem = &app.metrics.memory;
    if mem.total > 0 {
        right.push(format!("mem {:.0}% {}", mem.used_ratio() * 100.0, mem.pressure.label()));
    }
    right.push(Local::now().format("%H:%M").to_string());
    let used: usize = left.iter().map(|s| s.content.width()).sum();
    // On a narrow terminal the clock outlives the other segments.
    while right.len() > 1 && used + right.join("  │  ").width() + 2 > area.width as usize {
        right.remove(0);
    }
    let right_text = format!("{} ", right.join("  │  "));
    let pad = (area.width as usize).saturating_sub(used + right_text.width());
    left.push(Span::styled(" ".repeat(pad), Style::default().bg(bar_bg)));
    left.push(Span::styled(right_text, Style::default().fg(theme.muted).bg(bar_bg)));
    frame.render_widget(Paragraph::new(Line::from(left)), area);
    hits
}

pub fn bottom_bar(frame: &mut Frame, app: &App, area: Rect) {
    let theme = &app.theme;
    let p = app.panel();
    let (mode, mode_color) = if !app.pending_keys.is_empty() {
        (format!(" {} ", format_sequence(&app.pending_keys)), theme.warning)
    } else if p.visual_anchor.is_some() {
        (if p.visual_unset { " UNMARK " } else { " VISUAL " }.into(), theme.palette.purple)
    } else if app.focus == Focus::Sidebar && app.view == View::Files {
        (" SIDEBAR ".into(), theme.info)
    } else {
        (" NORMAL ".into(), theme.palette.accent)
    };
    let mut spans =
        vec![Span::styled(mode, Style::default().bg(mode_color).fg(theme.palette.bg).add_modifier(Modifier::BOLD))];

    let width = area.width as usize;
    if let Some(hint) = app.drag_hint() {
        let room = width.saturating_sub(spans[0].content.width() + 2);
        spans.push(Span::styled(format!(" {}", truncate(&hint, room)), Style::default().fg(theme.info)));
    } else if let Some(n) = app.current_notification() {
        let color = match n.level {
            Level::Info => theme.fg,
            Level::Warn => theme.warning,
            Level::Error => theme.error,
        };
        let room = width.saturating_sub(spans[0].content.width() + 2);
        spans.push(Span::styled(format!(" {}", truncate(&n.message, room)), Style::default().fg(color)));
    } else {
        let key = app.plugin_list.sort_of(p.id).unwrap_or(p.sort.key.label());
        let sort = format!("{key}{}", if p.sort.reverse { " ↓" } else { "" });
        if !p.marked.is_empty() {
            let (size, partial) = p.marked_size(|dir| app.dir_size(dir));
            // Folders count once they are measured (`toggle_dir_sizes`).
            let marked =
                format!(" {} marked · {}{} ·", p.marked.len(), human_size(size), if partial { "+" } else { "" });
            spans.push(Span::styled(marked, Style::default().fg(theme.marked).add_modifier(Modifier::BOLD)));
        }
        if let Some(clip) = &app.clipboard {
            let verb = if clip.mode == TransferMode::Move { "cut" } else { "copied" };
            spans.push(Span::styled(format!(" {} {verb} ·", clip.paths.len()), Style::default().fg(theme.info)));
        }
        let files = format!(
            " {} · panel {}/{} · sort {sort}{}{}",
            p.vfs.label(),
            app.active + 1,
            app.panels.len(),
            if p.show_hidden { " · hidden shown" } else { "" },
            if p.hide_gitignored && p.vfs.is_local() { " · gitignored hidden" } else { "" }
        );
        // The panel's settings mean nothing in the other views.
        let summary = if app.view == View::Files { files } else { format!(" {}", app.view.title()) };
        spans.push(Span::styled(summary, Style::default().fg(theme.muted)));
        let used: usize = spans.iter().map(|s| s.content.width()).sum();
        let hints = bottom_hints(app, width.saturating_sub(used + 1));
        let hints_w: usize = hints.iter().map(|s| s.content.width()).sum();
        spans.push(Span::raw(" ".repeat(width.saturating_sub(used + hints_w))));
        spans.extend(hints);
    }
    frame.render_widget(Paragraph::new(Line::from(spans)).style(Style::default().bg(theme.surface)), area);
}

/// The keys worth knowing right now, with the user's own bindings.
fn bottom_hints(app: &App, width: usize) -> Vec<Span<'static>> {
    let wanted: &[(Action, &str)] = match (app.view, app.panel().marked.is_empty()) {
        (View::Files, false) => &[
            (Action::Copy, "copy"),
            (Action::Cut, "cut"),
            (Action::Delete, "trash"),
            (Action::Clear, "clear"),
            (Action::Help, "help"),
        ],
        (View::Files, true) => &[
            (Action::ToggleSelect, "mark"),
            (Action::FuzzyFind, "find"),
            (Action::CommandPalette, "command"),
            (Action::Help, "help"),
            (Action::Quit, "quit"),
        ],
        _ => &[
            (Action::ViewFiles, "files"),
            (Action::CommandPalette, "command"),
            (Action::Help, "help"),
            (Action::Quit, "quit"),
        ],
    };
    let keys: Vec<(String, &str)> =
        wanted.iter().filter_map(|(a, label)| Some((app.keymap.keys_for(*a)?, *label))).collect();
    let pairs: Vec<(&str, &str)> = keys.iter().map(|(k, label)| (k.as_str(), *label)).collect();
    key_hints(&app.theme, &pairs, width)
}
