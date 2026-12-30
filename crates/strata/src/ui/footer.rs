//! Footer: jobs with progress bars, details of the hovered item and the
//! clipboard.

use std::sync::atomic::Ordering;

use chrono::{DateTime, Local};
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;
use ratatui::Frame;
use strata_config::Action;
use strata_core::inspect::HashAlgo;
use strata_core::jobs::JobState;
use strata_core::ops::TransferMode;
use strata_core::util::{human_size, permissions_string};
use strata_core::EntryKind;

use super::{block, gradient_bar, icons, key_hints, truncate, truncate_left};
use crate::app::App;

/// Rows the footer needs: every detail row and the borders.
pub fn height(app: &App) -> u16 {
    let g = &app.config.general;
    8 + u16::from(g.md5_checksum) + u16::from(g.sha256_checksum)
}

pub fn draw(frame: &mut Frame, app: &App, area: Rect) {
    let [jobs, meta, clip] =
        Layout::horizontal([Constraint::Percentage(34), Constraint::Percentage(33), Constraint::Percentage(33)])
            .areas(area);
    draw_jobs(frame, app, jobs);
    draw_metadata(frame, app, meta);
    draw_clipboard(frame, app, clip);
}

fn counter(text: String, app: &App) -> Line<'static> {
    Line::styled(text, Style::default().fg(app.theme.muted)).right_aligned()
}

fn draw_jobs(frame: &mut Frame, app: &App, area: Rect) {
    let theme = &app.theme;
    let jobs = app.jobs.jobs();
    let mut b = block(theme, app.border, "Jobs", false);
    if !jobs.is_empty() {
        b = b.title_bottom(counter(format!(" {}/{} ", app.jobs.running(), jobs.len()), app));
    }
    let inner = b.inner(area);
    frame.render_widget(b, area);
    if jobs.is_empty() {
        return frame
            .render_widget(Paragraph::new(Line::styled(" Nothing running", Style::default().fg(theme.muted))), inner);
    }

    // Each job takes two lines (name, then progress bar) and a spacer.
    let width = inner.width as usize;
    let mut lines = Vec::new();
    for job in jobs.iter().rev().take((inner.height as usize + 1) / 3) {
        let p = &job.progress;
        let state = job.state();
        let paused = state == JobState::Running && p.is_paused();
        let (icon, color) = match state {
            JobState::Running if paused => ("\u{f04c}", theme.warning),
            JobState::Running => ("\u{f110}", theme.info),
            JobState::Done => ("\u{f05d}", theme.success),
            JobState::Failed(_) => ("\u{f057}", theme.error),
            JobState::Cancelled => ("\u{f05e}", theme.warning),
        };
        let icon = match (app.config.general.icons, paused) {
            (true, _) => icon,
            (false, true) => "‖",
            (false, false) => "●",
        };
        let ratio = if state == JobState::Done { 1.0 } else { p.ratio() };
        let detail = match &state {
            JobState::Running => {
                let total = p.total_bytes.load(Ordering::Relaxed);
                let paused = if paused { "  paused" } else { "" };
                if total > 0 {
                    format!("  {}/{}{paused}", human_size(p.done_bytes.load(Ordering::Relaxed)), human_size(total))
                } else {
                    paused.to_string()
                }
            }
            JobState::Failed(e) => format!("  {e}"),
            _ => String::new(),
        };
        lines.push(Line::from(vec![
            Span::styled(
                truncate(&format!(" {}{detail}", job.label), width.saturating_sub(3)),
                Style::default().fg(theme.fg),
            ),
            Span::styled(format!(" {icon}"), Style::default().fg(color)),
        ]));
        let mut suffix = format!(" {:>3.0}%", ratio * 100.0);
        if state == JobState::Running && !paused && p.total_bytes.load(Ordering::Relaxed) > 0 {
            if let Some(speed) = p.throughput() {
                // Keep a usable bar: drop the time left, then the speed.
                let rate = format!(" · {}/s", human_size(speed.bytes_per_sec as u64));
                let eta = speed.eta.map(|t| format!(" · {} left", duration_text(t))).unwrap_or_default();
                let fits = |extra: &str| width >= (suffix.clone() + extra).chars().count() + 2 + 8;
                if fits(&format!("{rate}{eta}")) {
                    suffix = format!("{suffix}{rate}{eta}");
                } else if fits(&rate) {
                    suffix.push_str(&rate);
                }
            }
        }
        let bar_w = width.saturating_sub(suffix.chars().count() + 2);
        let mut bar = vec![Span::raw(" ")];
        bar.extend(gradient_bar(ratio, bar_w, theme.palette.blue, theme.palette.accent, theme.border));
        bar.push(Span::styled(suffix, Style::default().fg(theme.muted)));
        lines.push(Line::from(bar));
        lines.push(Line::raw(""));
    }
    frame.render_widget(Paragraph::new(lines), inner);
}

/// `45s`, `1m 12s`, `2h 05m`.
fn duration_text(t: std::time::Duration) -> String {
    let secs = t.as_secs();
    match secs {
        0..60 => format!("{secs}s"),
        60..3600 => format!("{}m {:02}s", secs / 60, secs % 60),
        _ => format!("{}h {:02}m", secs / 3600, secs % 3600 / 60),
    }
}

fn draw_metadata(frame: &mut Frame, app: &App, area: Rect) {
    let theme = &app.theme;
    let mut b = block(theme, app.border, "Details", false);
    let Some(e) = app.panel().hovered() else {
        let inner = b.inner(area);
        frame.render_widget(b, area);
        return frame
            .render_widget(Paragraph::new(Line::styled(" Nothing selected", Style::default().fg(theme.muted))), inner);
    };
    let inspected = app.inspection.path.as_ref() == Some(&e.path);
    let kind = match e.kind {
        EntryKind::Dir => "Directory".to_string(),
        EntryKind::Symlink { to_dir: true } => "Link to directory".into(),
        EntryKind::Symlink { .. } => "Link".into(),
        EntryKind::Other => "Special file".into(),
        EntryKind::File => match e.extension().as_str() {
            "" => "File".into(),
            ext => format!("{} file", ext.to_uppercase()),
        },
    };
    let kind = match app.inspection.arch.as_ref().filter(|_| inspected) {
        Some(arch) => format!("{kind} · {arch}"),
        None => kind,
    };
    let modified = e
        .modified
        .map(|t| DateTime::<Local>::from(t).format("%Y-%m-%d %H:%M:%S").to_string())
        .unwrap_or_else(|| "—".into());
    let mut rows = vec![
        ("Name", e.name.clone()),
        ("Type", kind),
        (
            "Size",
            match app.dir_size(&e.path) {
                Some(size) if e.kind == EntryKind::Dir => human_size(size),
                _ if e.is_dir() => "—".into(),
                _ => human_size(e.size),
            },
        ),
        ("Modified", modified),
        ("Permissions", e.mode.map(|m| format!("{} ({:o})", permissions_string(m), m)).unwrap_or_else(|| "—".into())),
    ];
    let g = &app.config.general;
    for (on, algo, key) in [(g.md5_checksum, HashAlgo::Md5, "MD5"), (g.sha256_checksum, HashAlgo::Sha256, "SHA-256")] {
        if !on || e.is_dir() {
            continue;
        }
        let value = match app.inspection.sums.as_ref().filter(|_| inspected) {
            Some(Ok(sums)) => sums.iter().find(|(a, _)| *a == algo).map(|(_, s)| s.clone()).unwrap_or_default(),
            Some(Err(err)) => format!("error: {err}"),
            None => "computing…".into(),
        };
        rows.push((key, value));
    }
    rows.push(("Path", e.path.to_string_lossy().into_owned()));
    let inner = b.inner(area);
    let shown = rows.len().min(inner.height as usize);
    if shown < rows.len() {
        b = b.title_bottom(counter(format!(" {shown}/{} ", rows.len()), app));
    }
    frame.render_widget(b, area);

    let key_w = 13;
    let value_w = (inner.width as usize).saturating_sub(key_w + 1);
    let lines: Vec<Line> = rows
        .into_iter()
        .map(|(k, v)| {
            let value = if k == "Path" { truncate_left(&v, value_w) } else { truncate(&v, value_w) };
            Line::from(vec![
                Span::styled(format!(" {k:<width$}", width = key_w - 1), Style::default().fg(theme.muted)),
                Span::styled(value, Style::default().fg(theme.fg)),
            ])
        })
        .collect();
    frame.render_widget(Paragraph::new(lines), inner);
}

fn draw_clipboard(frame: &mut Frame, app: &App, area: Rect) {
    let theme = &app.theme;
    let mut b = block(theme, app.border, "Clipboard", false);
    let Some(clip) = &app.clipboard else {
        let inner = b.inner(area);
        frame.render_widget(b, area);
        let key = |a| app.keymap.keys_for(a).unwrap_or_else(|| "?".into());
        let lines = vec![
            Line::styled(" Empty", Style::default().fg(theme.muted)),
            Line::from(key_hints(
                theme,
                &[(&key(Action::Copy), "copy"), (&key(Action::Cut), "cut")],
                inner.width as usize,
            )),
        ];
        return frame.render_widget(Paragraph::new(lines), inner);
    };
    let verb = if clip.mode == TransferMode::Move { "cut" } else { "copy" };
    b = b.title_bottom(counter(format!(" {verb} · {} ", clip.paths.len()), app));
    let inner = b.inner(area);
    frame.render_widget(b, area);

    let height = inner.height as usize;
    let overflow = clip.paths.len() > height;
    let shown = if overflow { height.saturating_sub(1) } else { clip.paths.len() };
    let mut lines: Vec<Line> = clip
        .paths
        .iter()
        .take(shown)
        .map(|p| {
            let entry = clip.vfs.stat(p).ok();
            let (icon, color) = match &entry {
                Some(e) => (icons::icon(e, app.config.general.icons), icons::color(e, theme)),
                None => ("", theme.muted),
            };
            Line::from(vec![
                Span::styled(format!(" {icon} "), Style::default().fg(color)),
                Span::styled(
                    truncate_left(&p.to_string_lossy(), (inner.width as usize).saturating_sub(4)),
                    Style::default().fg(theme.fg),
                ),
            ])
        })
        .collect();
    if overflow {
        lines.push(Line::styled(
            format!(" … and {} more", clip.paths.len() - shown),
            Style::default().fg(theme.muted).add_modifier(Modifier::ITALIC),
        ));
    }
    frame.render_widget(Paragraph::new(lines), inner);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn durations_read_naturally() {
        assert_eq!(duration_text(Duration::from_secs(45)), "45s");
        assert_eq!(duration_text(Duration::from_secs(72)), "1m 12s");
        assert_eq!(duration_text(Duration::from_secs(7500)), "2h 05m");
    }
}
