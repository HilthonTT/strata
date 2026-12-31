//! File panels: a filter line, a highlighted cursor row, icons, git markers
//! and a mode/position footer on the border.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use chrono::{DateTime, Local};
use ratatui::layout::{Constraint, Layout, Rect, Size};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Paragraph};
use ratatui::Frame;
use ratatui_image::Image;
use strata_config::{Action, Theme};
use strata_core::git::GitState;
use strata_core::ops::TransferMode;
use strata_core::util::{human_size, permissions_string};
use strata_core::vfs::same_vfs;
use strata_core::EntryKind;
use unicode_width::UnicodeWidthStr;

use super::{block, fit, highlight, icons, list_row, panels_focused, scrollbar, tag_color, truncate, truncate_left};
use crate::app::browse::panel::Panel;
use crate::app::input::mouse::Crumb;
use crate::app::preview::thumbs::{Grid, Slot};
use crate::app::{short_path, App};

pub fn draw(frame: &mut Frame, app: &mut App, area: Rect) {
    let n = app.panels.len() as u32;
    let rects = Layout::horizontal(vec![Constraint::Ratio(1, n); n as usize]).split(area);
    app.layout.grids = vec![None; rects.len()];
    app.thumbs.begin_frame();
    let crumbs = rects.iter().enumerate().map(|(i, rect)| draw_panel(frame, app, i, *rect)).collect();
    app.thumbs.end_frame();
    app.layout.panels = rects.to_vec();
    app.layout.crumbs = crumbs;
}

/// Draws a panel and returns where its location is printed.
fn draw_panel(frame: &mut Frame, app: &mut App, index: usize, area: Rect) -> Crumb {
    // Rows available below the border and the search line.
    let list_height = area.height.saturating_sub(3) as usize;
    app.apply_plugin_sort(index);
    // Inside the border, below the search line.
    let tiles = Rect { x: area.x + 1, y: area.y + 2, width: area.width.saturating_sub(2), height: list_height as u16 };
    let grid = app.panels[index]
        .is_grid()
        .then(|| Grid::fit(tiles.width, tiles.height, app.config.general.grid_tile_width, app.thumbs.cell_aspect()));
    match grid {
        Some(grid) => {
            app.panels[index].scroll_grid_into_view(grid.cols, grid.rows);
            app.layout.grids[index] = Some((tiles, grid));
            let (panel, thumbs) = (&app.panels[index], &mut app.thumbs);
            for slot in 0..grid.cols * grid.rows {
                let Some(entry) = panel.entry_at(panel.offset + slot) else {
                    break;
                };
                let picture = Grid::picture(grid.tile(tiles, slot));
                thumbs.want(&panel.vfs, entry, Size::new(picture.width, picture.height));
            }
        }
        None => app.panels[index].scroll_into_view(list_height),
    }
    app.prepare_plugin_cells(index, list_height);
    let app = &*app;

    let focused = index == app.active && panels_focused(app);
    let theme = &app.theme;
    let general = &app.config.general;
    let panel = &app.panels[index];

    let mut location = if panel.vfs.is_local() {
        short_path(&panel.cwd)
    } else {
        format!("{}:{}", panel.vfs.label(), panel.cwd.display())
    };
    if let Some(flat) = &panel.flat {
        location = format!("{location} · {}{}", flat.title, if flat.truncated { " (first matches)" } else { "" });
    } else if panel.tree_truncated && panel.tree {
        location = format!("{location} · tree (first {} items)", panel.len());
    }
    let folder = if general.icons { "\u{f07b} " } else { "" };
    let shown = truncate_left(&location, area.width.saturating_sub(8) as usize);
    let title = format!("{folder}{shown}");
    // The title sits after the corner and a space.
    let crumb = Crumb { x: area.x + 2 + folder.width() as u16, text: shown };

    let selecting = panel.visual_anchor.is_some() || !panel.marked.is_empty();
    let (mode_icon, mode) = match (selecting, panel.is_tree()) {
        (true, _) => ("\u{f0c8} ", "Select"),
        (false, true) => ("\u{f0645} ", "Tree"),
        (false, false) if grid.is_some() => ("\u{f11d9} ", "Grid"),
        (false, false) => ("\u{f06e} ", "Browser"),
    };
    let mode = format!(" {}{mode} ", if general.icons { mode_icon } else { "" });
    let position = match (panel.loading, panel.len()) {
        (true, _) => " ⟳ ".to_string(),
        (false, 0) => " 0/0 ".to_string(),
        (false, n) => format!(" {}/{n} ", panel.cursor + 1),
    };
    let muted = Style::default().fg(theme.muted);
    let b = block(theme, app.border, &title, focused)
        .title_bottom(Line::styled(mode, muted).right_aligned())
        .title_bottom(Line::styled(position, muted).right_aligned());
    let inner = b.inner(area);
    frame.render_widget(b, area);
    if inner.height < 2 {
        return crumb;
    }

    // Search line.
    let search_icon = if general.icons { "\u{f002}" } else { "/" };
    let search = if panel.filter.is_empty() {
        let key = app.keymap.keys_for(Action::Filter).unwrap_or_else(|| "/".into());
        Line::styled(format!(" {search_icon} {key} to filter"), muted)
    } else {
        let mut spans = vec![
            Span::styled(format!(" {search_icon} "), Style::default().fg(theme.palette.accent)),
            Span::styled(panel.filter.clone(), Style::default().fg(theme.fg)),
        ];
        if let Some(err) = &panel.filter_error {
            spans.push(Span::styled(format!("  {err}"), Style::default().fg(theme.error)));
        }
        Line::from(spans)
    };
    frame.render_widget(Paragraph::new(search), Rect { height: 1, ..inner });
    let list = Rect { y: inner.y + 1, height: inner.height - 1, ..inner };

    if let Some(err) = &panel.error {
        let p = Paragraph::new(Line::styled(format!(" {err}"), Style::default().fg(theme.error)));
        frame.render_widget(p, list);
        return crumb;
    }
    if panel.len() == 0 {
        let msg = match (panel.loading, panel.filter.is_empty() && panel.flat.is_none()) {
            (true, _) if panel.flat.is_some() => " searching…",
            (true, _) => " loading…",
            (false, true) => " This folder is empty",
            (false, false) => " No matches · esc goes back",
        };
        frame.render_widget(Paragraph::new(Line::styled(msg, muted)), list);
        return crumb;
    }
    if let Some(grid) = grid {
        draw_grid(frame, app, panel, list, grid, focused);
        return crumb;
    }

    let width = list.width as usize;
    let date_format = general.date_format.as_str();
    // Size, date and permissions, each with a leading space.
    let (size_w, date_w, perm_w) = (9, date_width(date_format), 9);
    let git_w = if general.git_status { 2 } else { 0 };
    let checkbox_w = if selecting && general.icons { 2 } else { 0 };
    // Folder sizes are pointless without the size column.
    let wanted = general.extra_columns.max(general.dir_sizes as u8).min(3) as usize;
    // Plugin columns come after the built-in ones and give way first.
    let plugin_columns = &app.plugin_list.columns;
    let widths: Vec<usize> = [size_w + 1, date_w + 1, perm_w + 1][..wanted]
        .iter()
        .copied()
        .chain(plugin_columns.iter().map(|c| c.width as usize + 1))
        .collect();
    let fits = extra_columns(widths.len() as u8, width, 2 + checkbox_w + git_w, general.name_percent, &widths);
    let shown = fits.min(wanted);
    let plugin_shown = fits - shown;
    let extra = widths[..fits].iter().sum::<usize>();
    let name_w = width.saturating_sub(2 + checkbox_w + extra + git_w);
    // A filtered tree lists matches by their relative path instead.
    let nested = panel.is_tree() && panel.filter.is_empty();

    // What is on strata's clipboard shows it: `+` copied, `-` cut.
    let clipboard = app.clipboard.as_ref().filter(|c| same_vfs(&c.vfs, &panel.vfs));
    let yanked: HashSet<&Path> = clipboard.iter().flat_map(|c| c.paths.iter().map(PathBuf::as_path)).collect();
    let cut = clipboard.is_some_and(|c| c.mode == TransferMode::Move);

    let lines: Vec<Line> = (panel.offset..(panel.offset + list.height as usize).min(panel.len()))
        .map(|row| {
            let entry = panel.entry_at(row).expect("row in range");
            let found = panel.search_positions(row);
            let positions = if found.is_empty() { &panel.visible[row].1 } else { &found };
            let on_clipboard = yanked.contains(entry.path.as_path());
            let is_cursor = row == panel.cursor;
            let marked = panel.is_marked(entry);
            let git = app.git_state(&panel.cwd, &entry.path);

            let mut name_style = Style::default().fg(icons::color(entry, theme));
            if git == Some(GitState::Ignored) {
                name_style = name_style.fg(theme.muted);
            }
            if marked {
                name_style = name_style.fg(theme.marked);
            }
            if is_cursor {
                name_style = name_style.add_modifier(Modifier::BOLD);
            }
            if on_clipboard && cut {
                name_style = name_style.add_modifier(Modifier::DIM);
            }

            let cursor_style = Style::default().fg(if focused { theme.palette.accent } else { theme.muted });
            let (sign, sign_color) = match (on_clipboard, cut) {
                (true, true) => ("-", theme.error),
                (true, false) => ("+", theme.success),
                (false, _) => (" ", theme.muted),
            };
            let mut spans = vec![
                Span::styled(if is_cursor { "▌" } else { " " }, cursor_style),
                Span::styled(sign, Style::default().fg(sign_color)),
            ];
            if checkbox_w > 0 {
                let (glyph, color) = if marked { ("\u{f0132} ", theme.marked) } else { ("\u{f0131} ", theme.muted) };
                spans.push(Span::styled(glyph, Style::default().fg(color)));
            }
            let mut guide_w = 0;
            if nested {
                let guide = tree_guide(panel.depth_at(row), entry.is_dir(), panel.is_expanded(entry));
                guide_w = guide.width();
                spans.push(Span::styled(guide, muted));
            }
            let icon = icons::icon(entry, general.icons);
            spans.push(Span::styled(format!("{icon} "), Style::default().fg(icons::color(entry, theme))));

            // Coloured dots for tags, after the name.
            let tags = app.tags.get(&entry.path);
            let dots = tags.len().min(3);
            let name_room = name_w.saturating_sub(guide_w + icon.width() + 1 + if dots > 0 { dots + 1 } else { 0 });
            let label = if nested { std::borrow::Cow::Borrowed(entry.name.as_str()) } else { panel.label(entry) };
            let name = truncate(&label, name_room);
            for (ci, ch) in name.chars().enumerate() {
                let style = if positions.contains(&(ci as u32)) {
                    name_style.fg(theme.palette.accent).add_modifier(Modifier::UNDERLINED)
                } else {
                    name_style
                };
                spans.push(Span::styled(ch.to_string(), style));
            }
            if dots > 0 {
                spans.push(Span::raw(" "));
                for tag in &tags[..dots] {
                    spans.push(Span::styled("●", Style::default().fg(tag_color(tag, theme))));
                }
            }
            spans.push(Span::raw(" ".repeat(name_room.saturating_sub(name.width()))));

            if shown >= 1 {
                let size = match (entry.kind, app.dir_size(&entry.path)) {
                    (EntryKind::Dir, Some(size)) => human_size(size),
                    (EntryKind::Dir, None) if general.dir_sizes && panel.vfs.is_local() => "…".to_string(),
                    _ if entry.is_dir() => "—".to_string(),
                    _ => human_size(entry.size),
                };
                spans.push(Span::styled(format!(" {size:>size_w$}"), muted));
            }
            if shown >= 2 {
                let date = entry
                    .modified
                    .map(|t| DateTime::<Local>::from(t).format(date_format).to_string())
                    .unwrap_or_default();
                spans.push(Span::styled(format!(" {}", fit(&date, date_w)), muted));
            }
            if shown >= 3 {
                let perms = entry.mode.map(permissions_string).unwrap_or_else(|| "—".into());
                spans.push(Span::styled(format!(" {}", fit(&perms, perm_w)), muted));
            }
            for (ci, column) in plugin_columns.iter().enumerate().take(plugin_shown) {
                let cell = app.plugin_list.cell(ci, &entry.path);
                let text = cell.map(|c| c.text.as_str()).unwrap_or_default();
                let style = cell.and_then(|c| c.style.as_deref()).or(column.style.as_deref());
                let color = style.and_then(|s| style_color(s, theme)).unwrap_or(theme.muted);
                spans.push(Span::styled(format!(" {}", fit(text, column.width as usize)), Style::default().fg(color)));
            }
            if git_w > 0 {
                let (marker, color) = match git {
                    Some(GitState::Modified) => ("M", theme.warning),
                    Some(GitState::Added) => ("A", theme.success),
                    Some(GitState::Untracked) => ("?", theme.success),
                    Some(GitState::Renamed) => ("R", theme.info),
                    Some(GitState::Deleted) => ("D", theme.error),
                    Some(GitState::Conflicted) => ("U", theme.error),
                    Some(GitState::Ignored) | None => (" ", theme.muted),
                };
                spans.push(Span::styled(format!(" {marker}"), Style::default().fg(color).add_modifier(Modifier::BOLD)));
            }
            Line::from(spans)
        })
        .collect();
    frame.render_widget(Paragraph::new(lines), list);
    if let Some(row) = list_row(list, panel.cursor, panel.offset) {
        highlight(frame, row, if focused { theme.cursor_bg } else { theme.surface });
    }
    scrollbar(frame, theme, area.right() - 1, list, panel.len(), panel.offset);
    crumb
}

/// Tiles of thumbnails (icons for folders and other files), each named
/// below its picture.
fn draw_grid(frame: &mut Frame, app: &App, panel: &Panel, area: Rect, grid: Grid, focused: bool) {
    let theme = &app.theme;
    let icons_on = app.config.general.icons;
    for slot in 0..grid.cols * grid.rows {
        let row = panel.offset + slot;
        let Some(entry) = panel.entry_at(row) else {
            break;
        };
        let tile = grid.tile(area, slot);
        if tile.bottom() > area.bottom() || tile.right() > area.right() {
            break;
        }
        let (is_cursor, marked) = (row == panel.cursor, panel.is_marked(entry));
        let border = match (is_cursor, marked) {
            (true, _) if focused => theme.palette.accent,
            (true, _) => theme.fg,
            (false, true) => theme.marked,
            (false, false) => theme.border,
        };
        let block = Block::bordered().border_type(BorderType::Rounded).border_style(Style::default().fg(border));
        frame.render_widget(block, tile);

        let picture = Grid::picture(tile);
        let shown = match app.thumbs.get(entry) {
            Some(Slot::Ready { protocol: Some((_, protocol)), .. }) => {
                let size = protocol.size();
                let fits = size.width <= picture.width && size.height <= picture.height;
                if fits {
                    let at = Rect {
                        x: picture.x + (picture.width - size.width) / 2,
                        y: picture.y + (picture.height - size.height) / 2,
                        width: size.width,
                        height: size.height,
                    };
                    frame.render_widget(Image::new(protocol), at);
                }
                fits
            }
            _ => false,
        };
        if !shown && picture.height > 0 {
            let icon = icons::icon(entry, icons_on);
            let pending = matches!(app.thumbs.get(entry), Some(Slot::Pending));
            let glyph = match (icon.trim().is_empty(), entry.is_dir()) {
                (false, _) => icon.to_string(),
                (true, true) => "[dir]".into(),
                (true, false) => format!(".{}", entry.extension()),
            };
            let mut lines = vec![Line::styled(glyph, Style::default().fg(icons::color(entry, theme)))];
            if pending {
                lines.push(Line::styled("…", Style::default().fg(theme.muted)));
            }
            let top = picture.y + picture.height.saturating_sub(lines.len() as u16) / 2;
            let at = Rect { y: top, height: (lines.len() as u16).min(picture.height), ..picture };
            frame.render_widget(Paragraph::new(lines).centered(), at);
        }

        let mut name_style = Style::default().fg(if marked { theme.marked } else { theme.fg });
        if is_cursor {
            name_style = name_style.add_modifier(Modifier::BOLD);
        }
        let tags = app.tags.get(&entry.path);
        let dots = tags.len().min(3);
        let room = (tile.width as usize).saturating_sub(2 + if dots > 0 { dots + 1 } else { 0 });
        let mut spans = vec![Span::styled(truncate(&entry.name, room), name_style)];
        if dots > 0 {
            spans.push(Span::raw(" "));
            spans.extend(tags[..dots].iter().map(|t| Span::styled("●", Style::default().fg(tag_color(t, theme)))));
        }
        let name = Rect { x: tile.x + 1, y: tile.bottom() - 2, width: tile.width.saturating_sub(2), height: 1 };
        frame.render_widget(Paragraph::new(Line::from(spans)).centered(), name);
    }
}

/// A colour a plugin named: a theme role (`muted`, `accent`, `error`...),
/// a tag colour, or anything ratatui parses (`#rrggbb`, `lightblue`...).
fn style_color(name: &str, theme: &Theme) -> Option<Color> {
    Some(match name {
        "fg" => theme.fg,
        "muted" => theme.muted,
        "accent" => theme.palette.accent,
        "error" => theme.error,
        "warning" => theme.warning,
        "success" => theme.success,
        "info" => theme.info,
        "red" | "orange" | "yellow" | "green" | "blue" | "purple" | "gray" => tag_color(name, theme),
        other => other.parse().ok()?,
    })
}

/// Indentation and expand arrow before a tree entry: two columns per
/// level, then `▸`/`▾` for folders.
fn tree_guide(depth: u16, is_dir: bool, expanded: bool) -> String {
    let arrow = match (is_dir, expanded) {
        (true, true) => "▾ ",
        (true, false) => "▸ ",
        (false, _) => "  ",
    };
    format!("{}{arrow}", "│ ".repeat(depth as usize))
}

/// How many of the extra columns (size, date, permissions; `widths` in
/// that order) to show, up to `wanted`. Names keep `name_percent` of the
/// width, or 20 columns when it is 0.
fn extra_columns(wanted: u8, width: usize, fixed: usize, name_percent: u16, widths: &[usize]) -> usize {
    let name_min = match name_percent {
        0 => 20,
        p => width * p.clamp(10, 100) as usize / 100,
    };
    let mut room = width.saturating_sub(fixed + name_min);
    let mut shown = 0;
    for &w in widths.iter().take(wanted as usize) {
        if w > room {
            break;
        }
        room -= w;
        shown += 1;
    }
    shown
}

/// Columns a date takes in `format`, measured on a sample date.
fn date_width(format: &str) -> usize {
    use chrono::TimeZone;
    let sample = Local.with_ymd_and_hms(2026, 12, 31, 23, 59, 59).single().unwrap_or_else(Local::now);
    // An invalid format makes chrono's Display fail, so format via `write!`.
    let mut out = String::new();
    if std::fmt::Write::write_fmt(&mut out, format_args!("{}", sample.format(format))).is_err() {
        return 16;
    }
    out.width().clamp(1, 40)
}

#[cfg(test)]
mod tests {
    use super::{date_width, extra_columns, tree_guide};

    #[test]
    fn tree_guides_indent_and_show_state() {
        assert_eq!(tree_guide(0, true, false), "▸ ");
        assert_eq!(tree_guide(2, true, true), "│ │ ▾ ");
        assert_eq!(tree_guide(1, false, false), "│   ");
    }

    const WIDTHS: [usize; 3] = [10, 17, 10];

    #[test]
    fn columns_fit_the_panel() {
        assert_eq!(extra_columns(2, 60, 4, 0, &WIDTHS), 2);
        assert_eq!(extra_columns(3, 60, 4, 0, &WIDTHS), 2, "permissions need more room");
        assert_eq!(extra_columns(3, 80, 4, 0, &WIDTHS), 3);
        assert_eq!(extra_columns(2, 40, 4, 0, &WIDTHS), 1);
        assert_eq!(extra_columns(2, 30, 4, 0, &WIDTHS), 0);
        assert_eq!(extra_columns(2, 60, 4, 50, &WIDTHS), 1, "the date would squeeze names");
        assert_eq!(extra_columns(2, 60, 4, 90, &WIDTHS), 0);
        assert_eq!(extra_columns(0, 200, 4, 0, &WIDTHS), 0);
    }

    #[test]
    fn date_width_follows_the_format() {
        assert_eq!(date_width("%Y-%m-%d %H:%M"), 16);
        assert_eq!(date_width("%d/%m"), 5);
    }
}
