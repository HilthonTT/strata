//! Application state and the main event loop.
//!
//! The behaviour is split by concern into submodules that each add an
//! `impl App` block: key handling, actions, commands, plugins, external
//! programs and the per-view logic.

mod actions;
mod archives;
mod clipboard;
pub use actions::short_path;
pub use archives::ArchiveUse;
mod commands;
mod control;
mod dirsize;
mod drives;
mod dupes;
mod elevate;
pub use commands::COMMANDS;
pub use vcs::GitReply;
mod external;
mod fileops;
mod find;
pub mod grep;
mod highlight;
mod holders;
mod input;
mod jump;
mod layouts;
pub use layouts::check_exists as check_layout;
pub mod mouse;
pub mod overlay;
pub mod panel;
mod plugins;
pub mod preview;
mod preview_data;
mod preview_docs;
mod preview_hex;
mod preview_markdown;
mod preview_media;
mod preview_nav;
#[cfg(feature = "sqlite")]
mod preview_sqlite;
mod remote_edit;
mod rename_pattern;
mod selections;
mod session;
pub mod sidebar;
pub mod sync;
mod tabs;
mod tags;
pub mod thumbs;
mod undo;
mod usage;
mod vcs;
mod views;
mod watch;
mod workers;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};

use anyhow::Result;
use ratatui::crossterm::event::{self, Event, KeyEventKind};
use ratatui::layout::{Rect, Size};
use ratatui_image::picker::Picker;
use strata_config::{Config, General, KeyPress, Keymap, Theme, ThemeRegistry};
use strata_core::inspect::HashAlgo;
use strata_core::jobs::Progress;
use strata_core::jobs::{JobManager, JobState};
use strata_core::nas::Connection;
use strata_core::ops::TransferMode;
use strata_core::sort::SortOptions;
use strata_core::ssh::SshHost;
use strata_core::tags::TagDb;
use strata_core::vfs::LocalVfs;
use strata_core::{EntryKind, VfsRef};
use strata_plugin::{Level, PluginHost, PluginValue};
use strata_sys::docker::Container;
use strata_sys::du::UsageReport;

use crate::event::{AppEvent, Metrics, NasStatus};
use crate::tui::Term;
use external::External;
use overlay::Overlay;
use panel::Panel;
use preview::PreviewContent;
use sidebar::Sidebar;

pub struct StartOptions {
    pub paths: Vec<PathBuf>,
    pub config_path: PathBuf,
    pub load_plugins: bool,
    /// Picker mode: opening a file picks it and quits (`--chooser-file`).
    pub chooser: bool,
    /// Open this named layout (`--layout`); missing is an error.
    pub layout: Option<String>,
    /// Command-palette lines to run once the panels are up (`--command`).
    pub commands: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum View {
    Files,
    Dashboard,
    Docker,
    Connections,
    Usage,
}

impl View {
    pub const ALL: [View; 5] = [View::Files, View::Dashboard, View::Docker, View::Connections, View::Usage];

    pub fn title(self) -> &'static str {
        match self {
            View::Files => "Files",
            View::Dashboard => "Dashboard",
            View::Docker => "Docker",
            View::Connections => "NAS",
            View::Usage => "Usage",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Focus {
    Panels,
    Sidebar,
}

pub struct Clipboard {
    pub vfs: VfsRef,
    pub paths: Vec<PathBuf>,
    pub mode: TransferMode,
}

pub struct Notification {
    pub message: String,
    pub level: Level,
    pub at: Instant,
}

#[derive(Default)]
pub struct DockerState {
    pub containers: Vec<Container>,
    pub error: Option<String>,
    pub cursor: usize,
    pub loading: bool,
    pub last: Option<Instant>,
}

pub struct NasState {
    pub statuses: HashMap<String, NasStatus>,
    pub last_up: HashMap<String, SystemTime>,
    pub cursor: usize,
    pub last_probe: Option<Instant>,
    /// Live SFTP sessions by connection name.
    pub sessions: HashMap<String, VfsRef>,
    /// Connections with a password in the keychain.
    pub saved_passwords: std::collections::HashSet<String>,
    /// Hosts in `~/.ssh/config`, reread with every probe.
    pub ssh_hosts: Vec<SshHost>,
}

pub struct DashboardState {
    pub usage: Option<UsageReport>,
    pub scanning: Option<PathBuf>,
    pub cancel: Arc<AtomicBool>,
    pub cursor: usize,
}

/// Details about the hovered file computed in the background.
#[derive(Default)]
pub struct Inspection {
    pub path: Option<PathBuf>,
    pub arch: Option<String>,
    /// `None` while computing (or disabled), then the checksums or an error.
    pub sums: Option<Result<Vec<(HashAlgo, String)>, String>>,
    progress: Arc<Progress>,
    /// Size and time of the version inspected.
    version: Option<(u64, Option<SystemTime>)>,
}

/// Screen regions from the last draw, for mouse hit-testing.
#[derive(Default)]
pub struct LayoutCache {
    pub panels: Vec<Rect>,
    pub sidebar: Option<Rect>,
    pub preview: Option<Rect>,
    pub list: Option<Rect>,
    /// First row shown in `list` (it scrolls with the cursor).
    pub list_offset: usize,
    /// Furthest the open help or text popup can scroll.
    pub popup_max_scroll: std::cell::Cell<usize>,
    /// Clickable views and tabs in the top bar.
    pub top: Vec<mouse::TopHit>,
    /// Where each panel prints its location, for clicks on path segments.
    pub crumbs: Vec<mouse::Crumb>,
    /// Each panel's grid and the area its tiles start from, when it shows one.
    pub grids: Vec<Option<(Rect, thumbs::Grid)>>,
    /// The open picker's box and its list rows.
    pub popup: std::cell::Cell<Option<Rect>>,
    pub popup_list: std::cell::Cell<Option<Rect>>,
    /// First picker row shown in `popup_list`.
    pub popup_offset: std::cell::Cell<usize>,
}

pub struct App {
    pub config: Config,
    pub config_path: PathBuf,
    pub themes: ThemeRegistry,
    pub theme: Theme,
    pub keymap: Keymap,
    pub local: VfsRef,

    pub panels: Vec<Panel>,
    pub active: usize,
    /// All tabs; the current one's panels live in `panels` (see `tabs.rs`).
    pub tabs: Vec<tabs::Tab>,
    pub tab: usize,
    git: vcs::GitCache,
    /// Visited folders for `jump` and `:z`.
    jumps: jump::Jumps,
    watch: watch::FsWatch,
    undo: undo::UndoHistory,
    remote_edits: remote_edit::RemoteEdits,
    /// Password typed for an SFTP login, offered for the keychain on success.
    pending_password: Option<(String, String)>,
    /// Password typed for an encrypted archive, offered for the keychain
    /// once it opens the archive.
    pending_archive_password: Option<(PathBuf, String)>,
    pub view: View,
    pub focus: Focus,
    pub sidebar: Sidebar,
    pub pinned: Vec<PathBuf>,
    pub overlay: Option<Overlay>,
    /// Overlays from background results that arrived while another was
    /// open, shown in turn once it closes.
    overlay_queue: std::collections::VecDeque<Overlay>,
    pub clipboard: Option<Clipboard>,
    pub jobs: JobManager<AppEvent>,
    pub notifications: Vec<Notification>,
    /// Notifications raised so far, to tell which ones a command raised.
    notified: u64,
    pub pending_keys: Vec<KeyPress>,
    pending_since: Instant,

    pub preview: PreviewContent,
    preview_for: Option<(PathBuf, Size)>,
    preview_due: Option<Instant>,
    preview_generation: u64,
    pub preview_area: Size,
    /// First preview line shown, for scrolling.
    pub preview_scroll: usize,
    /// Text searched for in the preview with `preview_find`.
    pub preview_query: Option<String>,
    preview_path: Option<PathBuf>,
    picker: Option<Picker>,
    /// Thumbnails for the grid view.
    pub thumbs: thumbs::Thumbs,
    highlighter: Option<Arc<highlight::Highlighter>>,
    pub inspection: Inspection,

    pub metrics: Metrics,
    pub docker: DockerState,
    pub nas: NasState,
    pub dashboard: DashboardState,
    pub usage: usage::UsageView,
    find_cancel: Arc<AtomicBool>,

    pub plugins: Option<PluginHost>,
    pub plugin_status: Vec<String>,
    pub open_plugin_panels: Vec<String>,
    pub plugin_panel_lines: HashMap<String, Vec<String>>,
    /// Columns and sort orders plugins added to the file list.
    pub plugin_list: plugins::ListExtras,
    plugin_refreshed: Instant,
    last_location: Option<(String, PathBuf)>,

    pub layout: LayoutCache,
    pub dir_sizes: dirsize::DirSizes,
    /// Transfers that can be resumed if their job fails, by job id.
    retryable: HashMap<u64, (strata_core::ops::Transfer, Arc<strata_core::ops::TransferLog>)>,
    /// How to run running jobs as root if they are refused, by job id.
    elevatable: HashMap<u64, strata_core::elevate::Privileged>,
    /// The last operation refused for lack of permission, for `:sudo`.
    refused: Option<strata_core::elevate::Privileged>,
    /// The last `:dupes` scan, for `:dupes keep` and the picker.
    dupes: Option<dupes::DupeScan>,
    /// Tags and colour labels on local items.
    pub tags: TagDb,
    /// The item last reported to plugins as hovered.
    last_hover: Option<PathBuf>,
    /// The view last reported to plugins.
    last_view: View,
    /// Border characters, from `border` and `border_chars`.
    pub border: ratatui::symbols::border::Set<'static>,
    last_click: Option<(Instant, u16, u16)>,
    /// Items being dragged with the mouse.
    drag: Option<mouse::Drag>,
    external: Option<External>,
    /// Set by `quit_cd`: report the last directory to the shell wrapper.
    cd_on_exit: bool,
    /// Picker mode: opening a file picks it instead.
    pub chooser: bool,
    /// What was picked in picker mode.
    pub chosen: Vec<PathBuf>,
    /// Lines from `--command`, run when the loop starts.
    startup_commands: Vec<String>,
    /// Listens for `strata --remote`; dropping it removes the socket.
    remote_server: Option<crate::remote::Server>,
    tx: Sender<AppEvent>,
    rx: Receiver<AppEvent>,
    /// Background directory listings for remote panels.
    listing_tx: panel::Lister,
    listing_rx: Receiver<panel::Listing>,
    should_quit: bool,
}

impl App {
    pub fn new(config: Config, opts: StartOptions, picker: Picker) -> Result<Self> {
        let (tx, rx) = mpsc::channel();
        let (listing_tx, listing_rx) = mpsc::channel();
        let config_dir = strata_config::config_dir();
        let (themes, theme_errors) = ThemeRegistry::load(&config_dir.join("themes"));

        let mut config = config;
        let mut theme_error = None;
        let mut start_error = None;
        let date_error = (!is_valid_date_format(&config.general.date_format)).then(|| {
            let bad = std::mem::replace(&mut config.general.date_format, General::default().date_format);
            format!("date_format '{bad}' is not a valid strftime format, using the default")
        });
        let theme = match themes.get(&config.general.theme) {
            Some(t) => t.clone(),
            None => {
                theme_error = Some(format!("unknown theme '{}', using the default", config.general.theme));
                themes.get("strata").cloned().expect("built-in theme exists")
            }
        };
        let theme = if config.general.transparent { theme.transparent() } else { theme };

        strata_core::util::set_si_units(config.general.si_units);
        let (border, bad_borders) = crate::ui::border_set(&config.general);
        let border_error = (!bad_borders.is_empty())
            .then(|| format!("border_chars: {} must be one character wide", bad_borders.join(", ")));
        let local: VfsRef = Arc::new(LocalVfs);
        let sort = SortOptions {
            key: config.general.sort,
            reverse: config.general.sort_reverse,
            dirs_first: config.general.dirs_first,
            case_sensitive: config.general.case_sensitive_sort,
        };
        let start_dir = (!config.general.start_dir.is_empty())
            .then(|| std::fs::canonicalize(strata_core::util::expand_tilde(&config.general.start_dir)).ok())
            .flatten()
            .filter(|d| d.is_dir());
        if start_dir.is_none() && !config.general.start_dir.is_empty() {
            start_error = Some(format!("start_dir '{}' is not a directory", config.general.start_dir));
        }
        let start_dirs = start_directories(&opts.paths, start_dir, config.general.panels.clamp(1, 6));
        let panels = start_dirs
            .into_iter()
            .map(|dir| {
                Panel::new(local.clone(), dir, sort, config.general.show_hidden, Some(listing_tx.clone()))
                    .with_gitignored_hidden(config.general.hide_gitignored)
                    .with_auto_grid(config.general.auto_grid)
            })
            .collect();

        let pinned = load_pins(&config);
        let picker = config.general.image_preview.then_some(picker);
        let jobs = JobManager::new(tx.clone(), AppEvent::Job);

        let highlighter =
            config.general.syntax_highlight.then(|| Arc::new(highlight::Highlighter::new(&theme.palette)));
        let mut app = Self {
            keymap: Keymap::preset(config.general.keymap),
            config_path: opts.config_path,
            themes,
            theme,
            local,
            panels,
            active: 0,
            tabs: vec![tabs::Tab::default()],
            tab: 0,
            git: vcs::GitCache::default(),
            jumps: jump::Jumps::default(),
            watch: watch::FsWatch::default(),
            undo: undo::UndoHistory::default(),
            remote_edits: remote_edit::RemoteEdits::default(),
            pending_password: None,
            pending_archive_password: None,
            view: View::Files,
            focus: Focus::Panels,
            sidebar: Sidebar::default(),
            pinned,
            overlay: None,
            overlay_queue: Default::default(),
            clipboard: None,
            jobs,
            notifications: Vec::new(),
            notified: 0,
            pending_keys: Vec::new(),
            pending_since: Instant::now(),
            preview: PreviewContent::Empty,
            preview_for: None,
            preview_due: None,
            preview_generation: 0,
            preview_area: Size::new(40, 20),
            preview_scroll: 0,
            preview_query: None,
            preview_path: None,
            thumbs: thumbs::Thumbs::new(picker.clone(), tx.clone()),
            picker,
            highlighter,
            inspection: Inspection::default(),
            metrics: Metrics::default(),
            docker: DockerState::default(),
            nas: NasState {
                statuses: HashMap::new(),
                last_up: HashMap::new(),
                cursor: 0,
                last_probe: None,
                sessions: HashMap::new(),
                saved_passwords: Default::default(),
                ssh_hosts: Vec::new(),
            },
            dashboard: DashboardState {
                usage: None,
                scanning: None,
                cancel: Arc::new(AtomicBool::new(false)),
                cursor: 0,
            },
            usage: Default::default(),
            find_cancel: Arc::new(AtomicBool::new(false)),
            plugins: None,
            plugin_status: Vec::new(),
            open_plugin_panels: Vec::new(),
            plugin_panel_lines: HashMap::new(),
            plugin_list: plugins::ListExtras::default(),
            plugin_refreshed: Instant::now(),
            last_location: None,
            layout: LayoutCache::default(),
            dir_sizes: dirsize::DirSizes::default(),
            retryable: HashMap::new(),
            elevatable: HashMap::new(),
            refused: None,
            dupes: None,
            tags: TagDb::default(),
            last_hover: None,
            last_view: View::Files,
            border,
            last_click: None,
            drag: None,
            external: None,
            cd_on_exit: false,
            chooser: opts.chooser,
            chosen: Vec::new(),
            startup_commands: opts.commands,
            remote_server: None,
            tx,
            rx,
            listing_tx,
            listing_rx,
            should_quit: false,
            config,
        };

        theme_errors
            .into_iter()
            .chain(theme_error)
            .chain(start_error)
            .chain(border_error)
            .chain(date_error)
            .for_each(|e| app.notify(e, Level::Warn));
        match TagDb::load(strata_config::data_dir().join("tags.tsv")) {
            Ok(tags) => app.tags = tags,
            Err(e) => app.notify(format!("tags: {e:#}"), Level::Warn),
        }
        if opts.load_plugins {
            app.load_plugins();
        }
        let overrides = app.config.keys.clone();
        for e in app.keymap.apply_overrides(&overrides) {
            app.notify(e, Level::Warn);
        }
        let general = &app.config.general;
        let restore = general.restore_session;
        let default_layout = general.default_layout.clone();
        match layouts::startup(opts.layout.as_deref(), !opts.paths.is_empty(), &default_layout, restore, app.chooser) {
            layouts::Startup::Layout { name, explicit: true } => {
                app.load_layout(name).map_err(anyhow::Error::msg)?;
            }
            layouts::Startup::Layout { name, explicit: false } => {
                if let Err(e) = app.load_layout(name) {
                    app.notify(format!("default_layout: {e}"), Level::Warn);
                    if restore {
                        app.restore_session();
                    }
                }
            }
            layouts::Startup::Session => {
                app.restore_session();
            }
            layouts::Startup::Paths => {}
        }
        app.rebuild_sidebar();
        if app.chooser {
            app.info("pick a file with enter (space marks several)");
        }
        Ok(app)
    }

    pub fn run(&mut self, terminal: &mut Term) -> Result<()> {
        workers::spawn_metrics(
            self.tx.clone(),
            Duration::from_millis(self.config.general.metrics_interval_ms.max(250)),
        );
        if self.config.general.check_updates {
            workers::check_for_update(self.tx.clone());
        }
        self.start_watcher();
        self.probe_connections();
        self.auto_connect();
        self.emit_plugin_event("startup");
        self.start_remote_control();
        self.drain_events();
        self.run_startup_commands();

        while !self.should_quit {
            terminal.draw(|frame| crate::ui::draw(frame, self))?;
            if event::poll(Duration::from_millis(50))? {
                // Handle every queued input before redrawing.
                loop {
                    match event::read()? {
                        Event::Key(key) if key.kind != KeyEventKind::Release => self.on_key(key),
                        Event::Mouse(mouse) => self.on_mouse(mouse),
                        Event::Paste(text) => self.on_paste(&text),
                        _ => {}
                    }
                    if !event::poll(Duration::ZERO)? || self.external.is_some() {
                        break;
                    }
                }
            }
            self.drain_events();
            self.tick();
            if let Some(ext) = self.external.take() {
                self.run_external(terminal, ext);
            }
        }
        self.emit_plugin_event("quit");
        Ok(())
    }

    /// Directory of the focused panel when the app quits.
    pub fn last_dir(&self) -> Option<PathBuf> {
        if !(self.cd_on_exit || self.config.general.cd_on_quit) {
            return None;
        }
        let p = self.panels.get(self.active)?;
        p.vfs.is_local().then(|| p.cwd.clone())
    }

    pub fn panel(&self) -> &Panel {
        &self.panels[self.active]
    }

    pub fn panel_mut(&mut self) -> &mut Panel {
        &mut self.panels[self.active]
    }

    pub fn notify(&mut self, message: impl Into<String>, level: Level) {
        self.notifications.push(Notification { message: message.into(), level, at: Instant::now() });
        self.notified += 1;
        if self.notifications.len() > 200 {
            self.notifications.remove(0);
        }
    }

    pub fn info(&mut self, message: impl Into<String>) {
        self.notify(message, Level::Info);
    }

    pub fn error(&mut self, message: impl Into<String>) {
        self.notify(message, Level::Error);
    }

    /// The notification to show in the status line, if still fresh.
    pub fn current_notification(&self) -> Option<&Notification> {
        let n = self.notifications.last()?;
        let ttl = if n.level == Level::Error { 10 } else { 4 };
        (n.at.elapsed() < Duration::from_secs(ttl)).then_some(n)
    }

    pub fn quit(&mut self) {
        self.should_quit = true;
    }

    /// Makes the shell wrapper `cd` into the focused directory on exit.
    pub fn quit_and_cd(&mut self) {
        self.cd_on_exit = true;
    }

    /// Rebuilds theme-dependent state after a theme change.
    pub(super) fn on_theme_changed(&mut self) {
        if self.config.general.syntax_highlight {
            self.highlighter = Some(Arc::new(highlight::Highlighter::new(&self.theme.palette)));
            self.invalidate_preview();
        }
    }

    pub fn reload_all(&mut self) {
        self.panels.iter_mut().for_each(Panel::reload);
        self.preview_for = None;
        self.invalidate_git();
    }

    /// A panel that lists remote locations in the background.
    pub(super) fn make_panel(&self, vfs: VfsRef, cwd: PathBuf, sort: SortOptions, show_hidden: bool) -> Panel {
        Panel::new(vfs, cwd, sort, show_hidden, Some(self.listing_tx.clone()))
            .with_gitignored_hidden(self.config.general.hide_gitignored)
            .with_auto_grid(self.config.general.auto_grid)
    }

    fn drain_events(&mut self) {
        // Local listings that were too slow to wait for.
        let active_id = self.panels.get(self.active).map(|p| p.id);
        let mut active_listed = false;
        for p in self.panels.iter_mut().chain(self.tabs.iter_mut().flat_map(|t| t.panels.iter_mut())) {
            active_listed |= p.poll_listing() && Some(p.id) == active_id;
        }
        if active_listed {
            self.invalidate_preview();
            self.on_flat_listed();
        }
        while let Ok(listing) = self.listing_rx.try_recv() {
            let id = listing.panel;
            let active = self.panels.get(self.active).is_some_and(|p| p.id == id);
            let panel = self
                .panels
                .iter_mut()
                .chain(self.tabs.iter_mut().flat_map(|t| t.panels.iter_mut()))
                .find(|p| p.id == id);
            if panel.is_some_and(|p| p.apply_listing(listing)) && active {
                self.invalidate_preview();
                self.on_flat_listed();
            }
        }
        while let Ok(event) = self.rx.try_recv() {
            self.on_event(event);
        }
    }

    fn on_event(&mut self, event: AppEvent) {
        match event {
            AppEvent::Job(done) => {
                self.job_finished_for_undo(done.id, &done.state);
                self.remote_download_finished(done.id, &done.state);
                let failure = match &done.state {
                    JobState::Failed(e) => Some(e.as_str()),
                    _ => None,
                };
                let mut hint = self.elevation_on_finish(done.id, failure).unwrap_or_default();
                if failure.is_some_and(holders::is_busy_error) {
                    hint = " (:holders shows what is using it)";
                }
                self.prune_retryable(done.id, &done.state);
                let (state, error) = match &done.state {
                    JobState::Done => ("done", None),
                    JobState::Failed(e) => ("failed", Some(e.clone())),
                    JobState::Cancelled => ("cancelled", None),
                    JobState::Running => ("running", None),
                };
                match &done.state {
                    JobState::Done => self.info(format!("✓ {}", done.label)),
                    JobState::Failed(e) => self.error(format!("{} failed{hint}: {e}", done.label)),
                    JobState::Cancelled => self.notify(format!("{} cancelled", done.label), Level::Warn),
                    JobState::Running => {}
                }
                self.dir_sizes.clear();
                self.reload_all();
                let mut data = vec![("label", PluginValue::str(&done.label)), ("state", PluginValue::str(state))];
                data.extend(error.map(|e| ("error", PluginValue::Str(e))));
                self.emit_plugin_event_with("job_done", PluginValue::map(data));
            }
            AppEvent::Metrics(m) => {
                let disks_changed = m.disks.len() != self.metrics.disks.len()
                    || m.disks.iter().zip(&self.metrics.disks).any(|(a, b)| a.mount_point != b.mount_point);
                self.metrics = *m;
                if disks_changed {
                    self.rebuild_sidebar();
                }
            }
            AppEvent::Thumb(done) => self.thumbs.finish(*done),
            AppEvent::Preview { generation, content } => {
                if generation == self.preview_generation {
                    self.preview = content;
                }
            }
            AppEvent::Docker(result) => {
                self.docker.loading = false;
                self.docker.last = Some(Instant::now());
                match result {
                    Ok(c) => {
                        self.docker.containers = c;
                        self.docker.error = None;
                    }
                    Err(e) => self.docker.error = Some(e),
                }
                self.docker.cursor = self.docker.cursor.min(self.docker.containers.len().saturating_sub(1));
            }
            AppEvent::DockerChanged => self.refresh_docker(),
            AppEvent::Nas(statuses) => {
                for s in statuses {
                    if matches!(s.reach, strata_core::nas::Reachability::Up { .. }) {
                        self.nas.last_up.insert(s.name.clone(), s.checked);
                    }
                    self.nas.statuses.insert(s.name.clone(), s);
                }
            }
            AppEvent::DiskUsage(report) => {
                if self.dashboard.scanning.as_ref() == Some(&report.root) {
                    self.dashboard.scanning = None;
                }
                self.dashboard.cursor = 0;
                self.dashboard.usage = Some(report);
            }
            AppEvent::UsageTree { root, tree } => self.on_usage_tree(root, tree),
            AppEvent::Found { root, files } => self.open_find_picker(root, files),
            AppEvent::Diagnosed { name, steps } => self.show_diagnosis(&name, steps),
            AppEvent::Connected { conn, result, path } => self.on_connected(conn, result, path),
            AppEvent::HostKey { conn, password, problem } => self.on_host_key(conn, password, *problem),
            AppEvent::Text { title, body } => {
                let lines = body.lines().map(str::to_string).collect::<Vec<_>>();
                let scroll = lines.len().saturating_sub(10);
                self.show_overlay(Overlay::Text(overlay::TextPopup { title, lines, scroll, colored: false }));
            }
            AppEvent::Notify { message, level } => self.notify(message, level),
            AppEvent::Inspected { path, arch } => {
                if self.inspection.path.as_ref() == Some(&path) {
                    self.inspection.arch = arch;
                }
            }
            AppEvent::Git { dir, status } => self.on_git_status(dir, status),
            AppEvent::GitDone(result) => self.on_git_done(result),
            AppEvent::FsChanged(paths) => {
                paths.iter().for_each(|p| self.dir_sizes.invalidate(p));
                self.on_fs_changed(paths);
            }
            AppEvent::DirSize { path, size } => self.on_dir_size(path, size),
            AppEvent::DirSizesDone { root } => self.on_dir_sizes_done(root),
            AppEvent::Grep { root, pattern, result } => self.on_grep_results(root, pattern, result),
            AppEvent::Keychain(names) => self.nas.saved_passwords = names,
            AppEvent::MountReady { conn, password } => self.mount_connection(conn, password),
            AppEvent::Then(finish) => finish(self),
            AppEvent::Checksum { path, sums } => {
                if self.inspection.path.as_ref() == Some(&path) {
                    self.inspection.sums = Some(sums);
                }
            }
            AppEvent::Report { title, lines } => {
                self.show_overlay(Overlay::Text(overlay::TextPopup { title, lines, scroll: 0, colored: true }));
            }
            AppEvent::SyncPlanned(request) => self.on_sync_planned(*request),
            AppEvent::Dupes { root, report } => self.on_dupes_found(root, report),
            AppEvent::Clipboard { text, message } => {
                self.set_clipboard(&text);
                self.info(message);
            }
            AppEvent::ArchiveOpened { panel, file, result } => self.on_archive_opened(panel, file, result),
            AppEvent::ArchiveToExtract { file, dest, result } => self.on_archive_to_extract(file, dest, result),
            AppEvent::ArchiveLocked { file, purpose, reason } => self.on_archive_locked(file, purpose, reason),
        }
    }

    /// Periodic work: key-sequence timeouts, previews, plugin refresh and
    /// polling views.
    fn tick(&mut self) {
        if self.overlay.is_none() {
            self.overlay = self.overlay_queue.pop_front();
        }
        if !self.pending_keys.is_empty() && self.pending_since.elapsed() > Duration::from_millis(900) {
            self.flush_pending_keys();
        }
        self.record_visits();
        self.track_location();
        self.track_view();
        self.track_hover();
        self.update_preview();
        self.update_inspection();
        self.update_git();
        self.sync_watches();
        self.flush_fs_changes();
        self.update_dir_sizes();

        if self.plugin_refreshed.elapsed() > Duration::from_secs(2) {
            self.refresh_plugin_ui();
        }
        if self.view == View::Docker
            && !self.docker.loading
            && self.docker.last.is_none_or(|t| t.elapsed() > Duration::from_secs(3))
        {
            self.refresh_docker();
        }
        if self.nas.last_probe.is_some_and(|t| t.elapsed() > Duration::from_secs(15)) {
            self.probe_connections();
        }
        if self.view == View::Dashboard {
            self.ensure_disk_usage();
        }
        self.process_plugin_requests();
    }

    /// Notices directory changes of the focused panel and tells plugins.
    fn track_location(&mut self) {
        let p = self.panel();
        let here = (p.vfs.label(), p.cwd.clone());
        if self.last_location.as_ref() != Some(&here) {
            self.last_location = Some(here);
            self.emit_plugin_event("cd");
            self.refresh_plugin_ui();
        }
    }

    /// Tells plugins when the view changes, however it was changed.
    fn track_view(&mut self) {
        if self.view != self.last_view {
            self.last_view = self.view;
            let name = self.view.title().to_lowercase();
            self.emit_plugin_event_with("view", PluginValue::map([("view", PluginValue::Str(name))]));
        }
    }

    /// Tells plugins when the cursor lands on another item.
    fn track_hover(&mut self) {
        if self.view != View::Files {
            return;
        }
        let hovered = self.panel().hovered().map(|e| e.path.clone());
        if hovered == self.last_hover {
            return;
        }
        self.last_hover = hovered.clone();
        if let Some(path) = hovered {
            self.emit_plugin_event_with(
                "hover",
                PluginValue::map([("path", PluginValue::str(path.to_string_lossy()))]),
            );
        }
    }

    fn update_preview(&mut self) {
        if !self.config.general.preview || self.view != View::Files {
            return;
        }
        let Some(entry) = self.panel().hovered().cloned() else {
            // Nor may a preview still being made show up later.
            self.preview_generation += 1;
            (self.preview_for, self.preview_due) = (None, None);
            self.preview = PreviewContent::Empty;
            return;
        };
        if self.preview_path.as_ref() != Some(&entry.path) {
            self.preview_path = Some(entry.path.clone());
            self.preview_scroll = 0;
            self.preview_query = None;
        }
        let key = (entry.path.clone(), self.preview_area);
        if self.preview_for.as_ref() != Some(&key) {
            // Previews are laid out for the pane, so a resize rebuilds them
            // too; meanwhile the old one stays up. Directories fit any size.
            let same_path = self.preview_for.as_ref().is_some_and(|(p, _)| *p == entry.path);
            self.preview_for = Some(key);
            if same_path && entry.is_dir() {
                return;
            }
            self.preview_generation += 1;
            if !same_path {
                self.preview = PreviewContent::Loading;
            }
            self.preview_due = Some(Instant::now() + Duration::from_millis(40));
        }
        if self.preview_due.is_some_and(|due| Instant::now() >= due) {
            self.preview_due = None;
            // Plugin previewers run Lua on this thread, so like the built-in
            // previews they wait until the cursor settles.
            if let Some(lines) = self.plugin_preview(&entry) {
                self.preview = lines;
                return;
            }
            preview::PreviewJob {
                generation: self.preview_generation,
                vfs: self.panel().vfs.clone(),
                entry,
                show_hidden: self.panel().show_hidden,
                size: self.preview_area,
                picker: self.picker.clone(),
                highlighter: self.highlighter.clone(),
                theme: self.theme.clone(),
                options: preview::PreviewOptions {
                    markdown: self.config.general.markdown_preview,
                    hex: self.config.general.hex_preview,
                    data: self.config.general.data_preview,
                    media: self.config.general.media_preview,
                },
            }
            .spawn(self.tx.clone());
        }
    }

    /// Inspects the hovered file for the metadata pane.
    fn update_inspection(&mut self) {
        if !self.config.general.footer || self.view != View::Files {
            return;
        }
        let hovered = self.panel().hovered().filter(|e| !e.is_dir() && e.kind != EntryKind::Other);
        let version = hovered.map(|e| (e.size, e.modified));
        let hovered = hovered.map(|e| e.path.clone());
        if hovered == self.inspection.path && version == self.inspection.version {
            return;
        }
        self.inspection.progress.cancel();
        let progress = Arc::new(Progress::default());
        self.inspection =
            Inspection { path: hovered.clone(), arch: None, sums: None, progress: progress.clone(), version };
        if let Some(path) = hovered {
            let g = &self.config.general;
            let algos = [(g.md5_checksum, HashAlgo::Md5), (g.sha256_checksum, HashAlgo::Sha256)]
                .into_iter()
                .filter_map(|(on, algo)| on.then_some(algo))
                .collect();
            workers::inspect(self.tx.clone(), self.panel().vfs.clone(), path, algos, progress);
        }
    }

    /// Runs `work` and hands its result to `done`: on a worker thread for
    /// remote filesystems, where each call is a network round trip that
    /// must not freeze the UI, and right away for local ones.
    pub(super) fn run_io<T: Send + 'static>(
        &mut self,
        vfs: &VfsRef,
        work: impl FnOnce() -> anyhow::Result<T> + Send + 'static,
        done: impl FnOnce(&mut App, anyhow::Result<T>) + Send + 'static,
    ) {
        if vfs.is_local() {
            let result = work();
            return done(self, result);
        }
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let result = work();
            let _ = tx.send(AppEvent::Then(Box::new(move |app: &mut App| done(app, result))));
        });
    }

    /// Shows an overlay for a result that arrived in the background. If one
    /// is already open it waits its turn, so it never takes over a prompt
    /// the user is typing in (where their next key would answer it).
    pub(super) fn show_overlay(&mut self, overlay: Overlay) {
        if self.overlay.is_none() {
            self.overlay = Some(overlay);
        } else {
            self.overlay_queue.push_back(overlay);
            self.info("a result is waiting: it opens when you close this");
        }
    }

    pub fn invalidate_preview(&mut self) {
        self.preview_for = None;
    }

    fn ensure_disk_usage(&mut self) {
        let p = self.panel();
        if !p.vfs.is_local() {
            return;
        }
        let root = p.cwd.clone();
        let current = self.dashboard.usage.as_ref().map(|u| &u.root);
        if current == Some(&root) || self.dashboard.scanning.as_ref() == Some(&root) {
            return;
        }
        self.dashboard.cancel.store(true, Ordering::Relaxed);
        let cancel = Arc::new(AtomicBool::new(false));
        self.dashboard.cancel = cancel.clone();
        self.dashboard.scanning = Some(root.clone());
        workers::disk_usage(self.tx.clone(), root, cancel);
    }

    pub fn refresh_docker(&mut self) {
        self.docker.loading = true;
        workers::list_containers(self.tx.clone());
    }

    /// Rereads `~/.ssh/config` and checks every listed connection.
    pub fn probe_connections(&mut self) {
        self.nas.last_probe = Some(Instant::now());
        self.nas.ssh_hosts = strata_core::ssh::SshConfig::load().hosts();
        workers::probe_connections(self.tx.clone(), self.listed_connections());
    }

    /// The connections view's rows: those in `config.toml`, then the
    /// `~/.ssh/config` hosts no saved connection already covers.
    pub fn listed_connections(&self) -> Vec<Connection> {
        self.config.connections.iter().cloned().chain(self.ssh_hosts().map(SshHost::to_connection)).collect()
    }

    /// The `~/.ssh/config` hosts listed after the saved connections.
    pub fn ssh_hosts(&self) -> impl Iterator<Item = &SshHost> {
        let saved = &self.config.connections;
        self.nas.ssh_hosts.iter().filter(move |h| {
            !saved.iter().any(|c| c.name.eq_ignore_ascii_case(&h.alias) || c.host.eq_ignore_ascii_case(&h.alias))
        })
    }
}

/// Whether chrono can format dates with `format`; an invalid one would
/// panic mid-draw.
fn is_valid_date_format(format: &str) -> bool {
    use chrono::format::{Item, StrftimeItems};
    !StrftimeItems::new(format).any(|i| matches!(i, Item::Error))
}

/// One directory per panel: the given paths, then `start_dir` or the
/// current directory for the rest.
fn start_directories(paths: &[PathBuf], start_dir: Option<PathBuf>, count: usize) -> Vec<PathBuf> {
    let cwd = start_dir.unwrap_or_else(|| {
        std::env::current_dir().unwrap_or_else(|_| dirs::home_dir().unwrap_or_else(|| PathBuf::from("/")))
    });
    let mut dirs: Vec<PathBuf> = paths
        .iter()
        .filter_map(|p| std::fs::canonicalize(p).ok())
        .map(|p| if p.is_dir() { p } else { p.parent().map(PathBuf::from).unwrap_or(p) })
        .collect();
    while dirs.len() < count.max(paths.len().min(6)) {
        dirs.push(cwd.clone());
    }
    dirs
}

fn pins_file() -> PathBuf {
    strata_config::data_dir().join("pinned.txt")
}

fn load_pins(config: &Config) -> Vec<PathBuf> {
    let mut pins: Vec<PathBuf> = config.pinned.iter().map(|p| strata_core::util::expand_tilde(p)).collect();
    if let Ok(text) = std::fs::read_to_string(pins_file()) {
        for line in text.lines().filter(|l| !l.trim().is_empty()) {
            let p = PathBuf::from(line);
            if !pins.contains(&p) {
                pins.push(p);
            }
        }
    }
    pins
}

/// An app with a panel for each of `dirs`, for tests.
#[cfg(test)]
pub(crate) fn test_app(dirs: &[&std::path::Path]) -> App {
    let options = StartOptions {
        paths: dirs.iter().map(|d| d.to_path_buf()).collect(),
        config_path: dirs[0].join("no-config.toml"),
        load_plugins: false,
        chooser: false,
        layout: None,
        commands: vec![],
    };
    let mut app = App::new(Config::default(), options, Picker::halfblocks()).unwrap();
    app.config.general.confirm_delete = false;
    app.active = 0;
    // A busy machine can take a while to list the folders.
    while app.panels.iter().any(|p| p.loading) {
        app.drain_events();
        std::thread::sleep(Duration::from_millis(5));
    }
    app
}

/// Runs the app's events until its jobs are done.
#[cfg(test)]
pub(crate) fn finish_jobs(app: &mut App) {
    let started = Instant::now();
    let mut idle = 0;
    while idle < 3 {
        assert!(started.elapsed() < Duration::from_secs(20), "the jobs never finished");
        app.drain_events();
        idle = if app.jobs.running() == 0 { idle + 1 } else { 0 };
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// A zip with `files`, opened as a (remote, read-only) filesystem.
#[cfg(test)]
pub(crate) fn test_archive(dir: &std::path::Path, files: &[&str]) -> VfsRef {
    use std::io::Write as _;
    let path = dir.join("test.zip");
    let mut zip = zip::ZipWriter::new(std::fs::File::create(&path).unwrap());
    for name in files {
        zip.start_file(*name, zip::write::SimpleFileOptions::default()).unwrap();
        zip.write_all(name.as_bytes()).unwrap();
    }
    zip.finish().unwrap();
    Arc::new(strata_core::vfs::ArchiveVfs::open(&path).unwrap())
}

#[cfg(test)]
mod tests {
    use super::overlay::{InputPurpose, InputState};
    use super::*;
    use strata_config::Action;

    fn hovered(app: &App) -> String {
        app.panel().hovered().map(|e| e.name.clone()).unwrap_or_default()
    }

    fn last_message(app: &App) -> String {
        app.notifications.last().map(|n| n.message.clone()).unwrap_or_default()
    }

    fn marked_tree(root: &std::path::Path) -> (PathBuf, PathBuf) {
        let (from, to) = (root.join("from"), root.join("to"));
        std::fs::create_dir_all(from.join("a")).unwrap();
        std::fs::create_dir(&to).unwrap();
        std::fs::write(from.join("a/x"), "x").unwrap();
        std::fs::write(from.join("b"), "b").unwrap();
        (from, to)
    }

    fn mark_everything_expanded(app: &mut App) {
        let p = app.panel_mut();
        p.set_tree(true);
        assert!(p.toggle_expand(), "a is hovered");
        p.mark_all();
        assert_eq!(p.marked.len(), 3);
    }

    #[test]
    fn deleting_a_marked_folder_and_its_contents_deletes_the_rest_too() {
        let dir = tempfile::tempdir().unwrap();
        let (from, _) = marked_tree(dir.path());
        let mut app = test_app(&[&from]);
        mark_everything_expanded(&mut app);
        app.dispatch(Action::DeletePermanent);
        finish_jobs(&mut app);
        assert!(!from.join("a").exists());
        assert!(!from.join("b").exists(), "{}", last_message(&app));
    }

    #[test]
    fn moving_a_marked_folder_and_its_contents_moves_the_rest_too() {
        let dir = tempfile::tempdir().unwrap();
        let (from, to) = marked_tree(dir.path());
        let mut app = test_app(&[&from, &to]);
        mark_everything_expanded(&mut app);
        app.dispatch(Action::MoveToOther);
        finish_jobs(&mut app);
        assert!(to.join("a/x").exists());
        assert!(to.join("b").exists(), "{}", last_message(&app));

        // The same with cut and paste, back again.
        app.active = 1;
        app.panel_mut().reload();
        mark_everything_expanded(&mut app);
        app.dispatch(Action::Cut);
        app.active = 0;
        app.dispatch(Action::Paste);
        finish_jobs(&mut app);
        assert!(from.join("a/x").exists() && from.join("b").exists(), "{}", last_message(&app));
    }

    #[test]
    fn toggling_hidden_files_keeps_the_cursor_and_relists_flat_listings() {
        let dir = tempfile::tempdir().unwrap();
        for name in [".a", "b", "c"] {
            std::fs::write(dir.path().join(name), "").unwrap();
        }
        let mut app = test_app(&[dir.path()]);
        app.panel_mut().move_to(1);
        assert_eq!(hovered(&app), "c");
        app.dispatch(Action::ToggleHidden);
        assert_eq!((app.panel().len(), hovered(&app).as_str()), (3, "c"));
        app.dispatch(Action::ToggleHidden);
        assert_eq!((app.panel().len(), hovered(&app).as_str()), (2, "c"));

        let wait = |app: &mut App| {
            while app.panel().loading {
                app.drain_events();
                std::thread::sleep(Duration::from_millis(5));
            }
        };
        app.run_command("flatten");
        wait(&mut app);
        assert_eq!(app.panel().len(), 2);
        app.dispatch(Action::ToggleHidden);
        wait(&mut app);
        assert_eq!(app.panel().len(), 3, "the walk had left hidden files out");
    }

    #[test]
    fn set_hidden_looks_at_the_focused_panel() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = test_app(&[dir.path()]);
        app.dispatch(Action::NewTab);
        app.dispatch(Action::ToggleHidden);
        app.run_command("tab 1");
        assert!(!app.panel().show_hidden, "toggled in the other tab only");
        app.run_command("set hidden on");
        assert!(app.panel().show_hidden);
    }

    #[test]
    fn typed_paths_work_on_every_filesystem() {
        let dir = tempfile::tempdir().unwrap();
        let root = std::fs::canonicalize(dir.path()).unwrap();
        std::fs::create_dir(root.join("sub")).unwrap();
        let archive = test_archive(&root, &["docs/a.txt"]);
        let mut app = test_app(&[&root]);
        app.run_command("local sub");
        assert_eq!(app.panel().cwd, root.join("sub"), "{}", last_message(&app));

        app.panel_mut().switch_vfs(archive, "/docs".into());
        app.run_command("cd ..");
        assert_eq!(app.panel().cwd, PathBuf::from("/"));
        app.run_command("cd ~/docs");
        assert_eq!(app.panel().cwd, PathBuf::from("/docs"));
    }

    #[test]
    fn grep_hits_open_from_an_archive_panel() {
        let dir = tempfile::tempdir().unwrap();
        let root = std::fs::canonicalize(dir.path()).unwrap();
        std::fs::write(root.join("hit.txt"), "x").unwrap();
        let archive = test_archive(&root, &["docs/a.txt"]);
        let mut app = test_app(&[&root]);
        app.panel_mut().switch_vfs(archive, "/".into());
        app.open_hit(&root, &grep::GrepHit { path: "hit.txt".into(), line: 1, text: String::new() });
        assert!(app.panel().vfs.is_local());
        assert_eq!((app.panel().cwd.clone(), hovered(&app).as_str()), (root, "hit.txt"));
    }

    #[test]
    fn pasted_text_updates_the_filter() {
        let dir = tempfile::tempdir().unwrap();
        for name in ["one", "two"] {
            std::fs::write(dir.path().join(name), "").unwrap();
        }
        let mut app = test_app(&[dir.path()]);
        app.overlay = Some(Overlay::Input(InputState::new("Filter", "", InputPurpose::Filter)));
        app.on_paste("two");
        assert_eq!(app.panel().filter, "two");
        assert_eq!(app.panel().len(), 1);
    }

    #[test]
    fn the_preview_empties_with_the_folder() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("only.txt"), "text").unwrap();
        let mut app = test_app(&[dir.path()]);
        app.update_preview();
        let generation = app.preview_generation;
        app.preview = PreviewContent::Text(vec!["text".into()]);

        std::fs::remove_file(dir.path().join("only.txt")).unwrap();
        app.reload_all();
        app.update_preview();
        assert!(matches!(app.preview, PreviewContent::Empty));
        app.on_event(AppEvent::Preview { generation, content: PreviewContent::Text(vec!["late".into()]) });
        assert!(matches!(app.preview, PreviewContent::Empty), "nor does a late one come back");
    }

    #[test]
    fn a_changed_file_is_inspected_again() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("f");
        std::fs::write(&file, "one").unwrap();
        let mut app = test_app(&[dir.path()]);
        app.config.general.footer = true;
        app.update_inspection();
        app.inspection.sums = Some(Ok(Vec::new()));
        app.update_inspection();
        assert!(app.inspection.sums.is_some(), "nothing changed");
        std::fs::write(&file, "another").unwrap();
        app.panel_mut().reload();
        app.update_inspection();
        assert!(app.inspection.sums.is_none(), "the checksums were of the old contents");
    }

    /// Opening a pipe waits for a writer, and reading it takes its data.
    #[cfg(unix)]
    #[test]
    fn pipes_are_not_read_for_the_preview() {
        let dir = tempfile::tempdir().unwrap();
        let made = std::process::Command::new("mkfifo").arg(dir.path().join("pipe")).status();
        if !made.is_ok_and(|s| s.success()) {
            return;
        }
        let mut app = test_app(&[dir.path()]);
        app.config.general.footer = true;
        app.update_inspection();
        assert_eq!(app.inspection.path, None);
        let started = Instant::now();
        while matches!(app.preview, PreviewContent::Empty | PreviewContent::Loading) {
            assert!(started.elapsed() < Duration::from_secs(3), "the preview never finished");
            app.update_preview();
            app.drain_events();
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    #[test]
    fn date_formats_are_checked() {
        assert!(is_valid_date_format("%Y-%m-%d %H:%M"));
        assert!(!is_valid_date_format("%Q"));
    }
}
