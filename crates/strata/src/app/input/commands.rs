//! The `:` command palette, prompt submission and completion.

use std::path::PathBuf;

use strata_config::Action;
use strata_core::nas::Connection;
use strata_core::ops::CopyOptions;
use strata_core::sort::SortKey;
use strata_core::util::expand_tilde;
use strata_plugin::Level;

use crate::app::input::overlay::{InputPurpose, InputState, Overlay, PickerPurpose, TextPopup};
use crate::app::system::external::{After, External, Wait};
use crate::app::App;

/// Built-in commands with a one-line description, for help and completion.
pub const COMMANDS: &[(&str, &str)] = &[
    ("cd", "cd <path> — change directory"),
    ("local", "local [path] — leave a remote filesystem"),
    ("z", "z [words] — jump to the best visited folder matching the words; no words: pick one"),
    ("history", "history — pick a folder to go back or forward to in this panel"),
    ("mkdir", "mkdir <name> — create a directory"),
    ("touch", "touch <name> — create a file"),
    ("rename", "rename <name> — rename the hovered item"),
    ("rename-pattern", "rename-pattern <pattern> — rename marked items: photo-{n:3}{.ext}, s/find/repl/gi"),
    (
        "select",
        "select <glob>|re:<regex>|tag:<name> — mark matching items; select save|add|load|delete <name>, select list — saved selections",
    ),
    (
        "layout",
        "layout save|load|delete <name>, layout rename <name> <new>, layout list — named sets of tabs and panels",
    ),
    ("find", "find [glob] [--size +100M] [--mtime -7d] [--type f|d|l] [--ext a,b] [--tag t] — list matches below here"),
    ("changes", "changes — list the files changed in git below this folder"),
    ("flatten", "flatten — list every file below this folder, or go back"),
    ("tree", "tree — show folders as an expandable tree, or go back to the list"),
    ("grid", "grid — show thumbnails of images and videos in a grid, or go back to the list"),
    ("tag", "tag [name] — tag or colour-label marked items (no name: menu)"),
    ("untag", "untag [name] — remove a tag, or every tag, from marked items"),
    ("tags", "tags [prune] — browse tagged items, or forget missing ones"),
    ("drives", "drives — removable drives: open, mount or eject"),
    ("mount", "mount <drive> — mount a removable drive and open it"),
    ("eject", "eject [drive] — unmount and power off a removable drive"),
    ("holders", "holders [path] — programs holding the hovered item (or anything in it) open"),
    ("duplicate", "duplicate — copy marked items next to themselves"),
    ("link", "link [-r] — paste the clipboard as (relative) symbolic links"),
    ("hardlink", "hardlink — paste the clipboard as hard links"),
    ("chmod", "chmod [-R] <mode> — set permissions (755, u+x, go-w)"),
    ("chown", "chown [-R] <user[:group]> — change the owner"),
    ("compare", "compare — diff two marked items, or the hovered one with the next panel"),
    ("sync", "sync [--mirror] [--newer] [--verify] [--dry-run] — copy missing and changed files into the next panel"),
    ("paste", "paste [--verify] — paste the clipboard here; --verify checks each copy against the original"),
    ("du", "du [path] — browse what takes up space below a folder: l opens, h goes up, d d trashes"),
    ("dupes", "dupes [keep oldest|newest|shortest] — find duplicate files here, or trash all but one copy"),
    ("checksum", "checksum [md5|sha1|sha256|sha512] — show checksums, or copy one"),
    ("verify", "verify [hash] — check a file against a hash, or a checksum file's list"),
    ("compress", "compress [--password] [name] — pack marked items into a .zip or .tar.* archive (AES-256 zip)"),
    ("extract", "extract — unpack the hovered archive here"),
    (
        "git",
        "git [diff|stage|unstage|discard|log|blame|commit [message]] — on marked items; no args: menu; else runs git",
    ),
    ("pause", "pause — pause or resume the latest running job"),
    ("limit", "limit [rate|off] — cap the speed of new copies this session, e.g. 10M; no rate: show it"),
    ("retry", "retry — resume the latest failed or cancelled copy"),
    ("sudo", "sudo — run the last operation refused for lack of permission as root"),
    ("trash", "trash — browse, restore and delete trashed items"),
    ("empty-trash", "empty-trash — delete everything in the trash for good"),
    ("theme", "theme <name> — switch theme"),
    ("sort", "sort name|size|modified|ext|<plugin sort> [rev]"),
    ("set", "set hidden|gitignored|preview|sidebar|footer|icons|dir_sizes [on|off]"),
    ("connect", "connect <name|url> — open a connection: smb, nfs, sftp, s3, davs, ftp or rclone://remote"),
    ("disconnect", "disconnect <name> — unmount a share"),
    ("diagnose", "diagnose <name> — test a connection step by step"),
    ("sh", "sh <command> — run a shell command here: {f} item, {s} marked items, {n} name, {d} directory"),
    ("each", "each <command> — run a command once per marked item ({f}, {n}; else the item is appended)"),
    ("grep", "grep <pattern> — search file contents"),
    ("tab", "tab <n> — go to tab n (or open a new one)"),
    ("undo", "undo — undo the last file operation"),
    ("password", "password <name> — save a NAS password in the keychain"),
    ("forget", "forget [name] — remove a saved NAS password (no name: the hovered archive's)"),
    ("config", "config — edit config.toml"),
    ("plugins", "plugins — list loaded plugins"),
    ("messages", "messages — notification history"),
    ("files", "files — files view"),
    ("dashboard", "dashboard — disks, I/O and memory"),
    ("docker", "docker — containers"),
    ("connections", "connections — NAS connections"),
    ("usage", "usage — the disk usage view of the last scan (or of this folder)"),
    ("help", "help — key bindings"),
    ("quit", "quit — exit strata"),
];

impl App {
    pub fn run_command(&mut self, line: &str) {
        let line = line.trim().trim_start_matches(':');
        if line.is_empty() {
            return;
        }
        if let Some(rest) = line.strip_prefix('!') {
            return self.run_shell_line(rest.trim());
        }
        let (cmd, args) = line.split_once(char::is_whitespace).map(|(c, a)| (c, a.trim())).unwrap_or((line, ""));
        match cmd {
            "cd" => {
                let target = if args.is_empty() { "~" } else { args };
                let path = self.resolve(target);
                self.cd(path);
            }
            "z" | "jump" => self.z_command(args),
            "local" => {
                let path = if self.panel().vfs.is_local() && !args.is_empty() {
                    self.resolve(args)
                } else {
                    // Joining an absolute path replaces the home folder.
                    dirs::home_dir().unwrap_or_default().join(expand_tilde(args))
                };
                self.cd_local(path);
            }
            "mkdir" if !args.is_empty() => self.create(args, true),
            "touch" if !args.is_empty() => self.create(args, false),
            "rename" if !args.is_empty() => {
                if let Some(path) = self.panel().hovered().map(|e| e.path.clone()) {
                    self.rename(path, args);
                }
            }
            "select" if self.selection_command(args) => {}
            "select" => {
                let n = match args.strip_prefix("tag:") {
                    Some(tag) => self.select_tagged(tag),
                    None => match self.panel_mut().mark_matching(if args.is_empty() { "*" } else { args }) {
                        Ok(n) => n,
                        Err(e) => return self.error(format!("select: {e}")),
                    },
                };
                self.info(format!("marked {n} item(s)"));
            }
            "layout" | "layouts" => self.layout_command(args),
            "rename-pattern" | "rename-all" | "rp" => self.rename_pattern_command(args),
            "find" => self.find_command(args),
            "changes" => self.dispatch(Action::GitChanges),
            "flatten" | "flat" => self.toggle_flatten(),
            "tree" => self.dispatch(Action::ToggleTree),
            "grid" | "thumbnails" => self.dispatch(Action::ToggleGrid),
            "tag" => self.tag_command(args),
            "untag" => self.untag_command(args),
            "tags" => self.tags_command(args),
            "drives" => self.drives_command(""),
            "mount" => self.drives_command(args),
            "eject" => self.eject_command(args),
            "holders" | "lsof" | "in-use" => self.holders_command(args),
            "duplicate" | "dup" => self.dispatch(Action::Duplicate),
            "link" | "symlink" | "ln" => match args {
                "" => self.dispatch(Action::PasteSymlink),
                "-r" | "--relative" => self.dispatch(Action::PasteRelativeSymlink),
                _ => self.error("usage: link [-r]"),
            },
            "hardlink" => self.dispatch(Action::PasteHardlink),
            "chmod" if !args.is_empty() => {
                if self.ensure_writable() {
                    let (vfs, paths) = (self.panel().vfs.clone(), self.panel().targets());
                    if !paths.is_empty() {
                        self.start_chmod(vfs, paths, args);
                    }
                }
            }
            "chown" if !args.is_empty() => self.chown_command(args),
            "chown" => self.error("usage: chown [-R] user[:group]"),
            "compare" | "diff" => self.dispatch(Action::Compare),
            "sync" => self.sync_command(args),
            "paste" => match args {
                "" => self.dispatch(Action::Paste),
                "--verify" | "-v" if !self.ensure_writable() => {}
                "--verify" | "-v" => self.paste_with(CopyOptions { verify: true, ..Default::default() }),
                _ => self.error("usage: paste [--verify]"),
            },
            "dupes" | "duplicates" => self.dupes_command(args),
            "checksum" | "hash" => self.checksum(Some(args)),
            "compress" => self.compress_command(args),
            "extract" => self.extract_command(),
            "pause" => self.dispatch(Action::PauseJob),
            "limit" | "bwlimit" => self.limit_command(args),
            "retry" | "resume" => self.dispatch(Action::RetryJob),
            "sudo" | "root" => self.dispatch(Action::RetryAsRoot),
            "verify" => self.verify(args),
            "trash" => self.dispatch(Action::OpenTrash),
            "git" => self.git_command(args),
            "empty-trash" => match strata_core::trash::list() {
                Ok(items) if items.is_empty() => self.info("the trash is empty"),
                Ok(items) => {
                    let message = format!("Empty the trash ({} items)? This cannot be undone.", items.len());
                    self.overlay = Some(Overlay::Confirm(crate::app::input::overlay::ConfirmState {
                        message,
                        action: crate::app::input::overlay::Confirm::EmptyTrash,
                    }));
                }
                Err(e) => self.error(format!("{e:#}")),
            },
            "theme" if args.is_empty() => self.open_theme_picker(),
            "theme" => {
                if self.apply_theme(args, true) {
                    self.info(format!("theme: {args}"));
                }
            }
            "sort" => self.sort_command(args),
            "set" => self.set_command(args),
            "connect" => self.connect_command(args),
            "disconnect" | "unmount" => match self.connection(args) {
                Some(conn) => self.unmount(conn),
                None if cmd == "unmount" => self.eject_command(args),
                None => self.error(format!("no connection named '{args}'")),
            },
            "diagnose" | "test" => match self.connection(args) {
                Some(conn) => self.start_diagnose(conn),
                None => self.error(format!("no connection named '{args}'")),
            },
            "sh" | "shell" if !args.is_empty() => self.run_shell_line(args),
            "each" if !args.is_empty() => self.run_each(args),
            "each" => self.error("usage: each <command>, e.g. each gzip -k {f}"),
            "grep" | "rg" | "search" => {
                if args.is_empty() {
                    self.dispatch(Action::ContentSearch);
                } else {
                    self.start_content_search(args);
                }
            }
            "tab" => match args.parse::<usize>() {
                Ok(n) if n >= 1 => self.switch_tab(n - 1, false),
                _ => self.dispatch(Action::NewTab),
            },
            "undo" => self.dispatch(Action::Undo),
            "password" => match self.connection(args) {
                Some(conn) => self.prompt_save_password(conn.name),
                None => self.error(format!("no connection named '{args}'")),
            },
            "forget" if args.is_empty() => self.forget_archive_password(),
            "forget" => match self.connection(args) {
                Some(conn) => self.forget_password(&conn.name),
                None => self.error(format!("no connection named '{args}'")),
            },
            "config" => {
                let path = self.config_path.clone();
                if !path.exists() {
                    let _ = path.parent().map(std::fs::create_dir_all);
                    let _ = std::fs::write(&path, strata_config::Config::template());
                }
                self.queue_external(External::Edit(vec![path]));
                self.notify("restart strata to apply config changes", Level::Info);
            }
            "plugins" => self.show_plugins(),
            "messages" | "log" => {
                let lines = self
                    .notifications
                    .iter()
                    .map(|n| format!("{:>5}  {}", format!("{:?}", n.level).to_lowercase(), n.message))
                    .collect::<Vec<_>>();
                let scroll = lines.len().saturating_sub(10);
                self.overlay =
                    Some(Overlay::Text(TextPopup { title: "Messages".into(), lines, scroll, colored: false }));
            }
            "files" => self.dispatch(Action::ViewFiles),
            "dashboard" => self.dispatch(Action::ViewDashboard),
            "docker" => self.dispatch(Action::ViewDocker),
            "connections" | "nas" => self.dispatch(Action::ViewConnections),
            "du" | "ncdu" => self.du_command(args),
            "usage" => self.dispatch(Action::ViewUsage),
            "help" => self.dispatch(Action::Help),
            "q" | "quit" | "exit" => self.dispatch(Action::Quit),
            "q!" => self.quit(),
            _ => {
                if let Some(action) = Action::from_name(cmd) {
                    self.dispatch(action);
                } else if self.plugins.as_ref().is_some_and(|p| p.has_command(cmd)) {
                    self.run_plugin_command(cmd, args);
                } else {
                    self.error(format!("unknown command: {cmd}"));
                }
            }
        }
    }

    /// Resolves a path typed by the user against the focused panel.
    pub(crate) fn resolve(&self, input: &str) -> PathBuf {
        let p = self.panel();
        if p.vfs.is_local() {
            let path = expand_tilde(input);
            normalize(&if path.is_absolute() { path } else { p.cwd.join(path) })
        } else {
            let path = if input.starts_with('/') {
                PathBuf::from(input)
            } else if input == "~" {
                p.vfs.home()
            } else if let Some(rest) = input.strip_prefix("~/") {
                p.vfs.join(&p.vfs.home(), rest)
            } else {
                p.vfs.join(&p.cwd, input)
            };
            PathBuf::from(strata_core::util::posix(&normalize(&path)))
        }
    }

    fn sort_command(&mut self, args: &str) {
        let mut parts = args.split_whitespace();
        let key = match parts.next() {
            Some("name") => SortKey::Name,
            Some("size") => SortKey::Size,
            Some("modified") | Some("time") | Some("mtime") => SortKey::Modified,
            Some("ext") | Some("extension") => SortKey::Extension,
            Some(name) if self.plugin_list.sorts.iter().any(|s| s.name == name) => {
                let name = name.to_string();
                self.panel_mut().sort.reverse = matches!(parts.next(), Some("rev") | Some("reverse") | Some("desc"));
                return self.set_plugin_sort(Some(name));
            }
            _ => return self.error("usage: sort name|size|modified|ext|<plugin sort> [rev]"),
        };
        self.set_plugin_sort(None);
        let reverse = matches!(parts.next(), Some("rev") | Some("reverse") | Some("desc"));
        let p = self.panel_mut();
        p.sort.key = key;
        p.sort.reverse = reverse;
        p.resort();
    }

    fn set_command(&mut self, args: &str) {
        let mut parts = args.split_whitespace();
        let (Some(name), value) = (parts.next(), parts.next()) else {
            return self.error("usage: set hidden|gitignored|preview|sidebar|footer|icons|dir_sizes [on|off]");
        };
        let g = &self.config.general;
        let current = match name {
            "hidden" => self.panel().show_hidden,
            // On means shown, like `hidden`.
            "gitignored" => !g.hide_gitignored,
            "preview" => g.preview,
            "sidebar" => g.sidebar,
            "footer" => g.footer,
            "icons" => g.icons,
            "dir_sizes" => g.dir_sizes,
            _ => return self.error(format!("unknown setting '{name}'")),
        };
        let wanted = match value {
            Some("on" | "true" | "yes" | "1") => true,
            Some("off" | "false" | "no" | "0") => false,
            _ => !current,
        };
        if wanted == current {
            return;
        }
        match name {
            "hidden" => self.dispatch(Action::ToggleHidden),
            "gitignored" => self.dispatch(Action::ToggleGitignored),
            "preview" => self.dispatch(Action::TogglePreview),
            "sidebar" => self.dispatch(Action::ToggleSidebar),
            "footer" => self.dispatch(Action::ToggleFooter),
            "dir_sizes" => self.dispatch(Action::ToggleDirSizes),
            _ => self.config.general.icons = wanted,
        }
    }

    fn connect_command(&mut self, args: &str) {
        if args.is_empty() {
            return self.dispatch(Action::ViewConnections);
        }
        if let Some(conn) = self.connection(args) {
            return self.open_connection(conn);
        }
        match Connection::from_url("", args) {
            Some(conn) => self.open_connection(conn),
            None => self.error(format!("not a saved connection or URL: {args}")),
        }
    }

    /// A saved connection, or a `~/.ssh/config` host, by name.
    pub(crate) fn connection(&self, name: &str) -> Option<Connection> {
        self.listed_connections().into_iter().find(|c| c.name == name)
    }

    fn create(&mut self, name: &str, dir: bool) {
        let p = self.panel();
        let into = p.target_dir();
        let path = p.vfs.join(&into, name);
        let vfs = p.vfs.clone();
        // The outermost path that does not exist yet is what undo removes.
        let first = name.split(['/', '\\']).find(|s| !s.is_empty()).unwrap_or(name).to_string();
        let first_path = vfs.join(&into, &first);
        let work = {
            let (vfs, path) = (vfs.clone(), path.clone());
            move || {
                // Walked up from `path` itself: `first_path` is wrong for an
                // absolute name or one going up with `..`.
                let mut created = None;
                let mut at = Some(path.clone());
                while let Some(p) = at.filter(|p| !vfs.exists(p)) {
                    at = vfs.parent(&p);
                    created = Some(p);
                }
                if dir {
                    vfs.create_dir(&path)?;
                } else {
                    if let Some(parent) = vfs.parent(&path).filter(|parent| !vfs.exists(parent)) {
                        vfs.create_dir(&parent)?;
                    }
                    vfs.create_file(&path)?;
                }
                Ok(created)
            }
        };
        self.run_io(&vfs.clone(), work, move |app, result| match result {
            Ok(created) => {
                app.panel_mut().reload();
                app.show_new_item(&first_path);
                let data = strata_plugin::PluginValue::map([
                    ("path", strata_plugin::PluginValue::str(path.to_string_lossy())),
                    ("dir", strata_plugin::PluginValue::Bool(dir)),
                ]);
                if let Some(path) = created {
                    app.push_undo(
                        format!("create {first}"),
                        vec![crate::app::files::undo::UndoOp::Created { vfs, path }],
                    );
                }
                app.emit_plugin_event_with("create", data);
            }
            Err(e) => app.error(format!("{e:#}")),
        });
    }

    fn rename(&mut self, from: PathBuf, new_name: &str) {
        if new_name.contains('/') || new_name.contains('\\') {
            return self.error("names cannot contain path separators");
        }
        let vfs = self.panel().vfs.clone();
        let Some(dir) = vfs.parent(&from) else { return };
        let to = vfs.join(&dir, new_name);
        if to == from {
            return;
        }
        let target = strata_plugin::PluginValue::strings([to.to_string_lossy().into_owned()]);
        if self.plugin_vetoes("before_rename", std::slice::from_ref(&from), [("to", target)]) {
            return;
        }
        let new_name = new_name.to_string();
        let work = {
            let (vfs, from, to, new_name) = (vfs.clone(), from.clone(), to.clone(), new_name.clone());
            move || {
                // Where case is ignored, `Notes` "exists" while renaming `notes`.
                let recased = from.file_name().is_some_and(|n| {
                    let old = n.to_string_lossy();
                    old != new_name.as_str() && old.to_lowercase() == new_name.to_lowercase()
                });
                let taken = match recased {
                    true => vfs.read_dir(&dir)?.iter().any(|e| e.name == new_name),
                    false => vfs.exists(&to),
                };
                if taken {
                    anyhow::bail!("'{new_name}' already exists");
                }
                vfs.rename(&from, &to)
            }
        };
        self.run_io(&vfs.clone(), work, move |app, result| match result {
            Ok(()) => {
                if vfs.is_local() {
                    app.tags.moved(&from, &to);
                }
                app.emit_rename_event(&from, &to);
                app.panel_mut().reload();
                app.show_new_item(&to);
                app.push_undo(
                    format!("rename to {new_name}"),
                    vec![crate::app::files::undo::UndoOp::Rename { vfs, from, to }],
                );
            }
            Err(e) => app.error(format!("{e:#}")),
        });
    }

    /// Puts the cursor on an item just created or renamed. A filter hiding
    /// it is cleared; if it is a hidden file, the status line says so.
    fn show_new_item(&mut self, path: &std::path::Path) {
        let p = self.panel_mut();
        p.focus_path(path);
        if p.loading || p.hovered().is_some_and(|e| e.path == path) {
            return;
        }
        if !p.filter.is_empty() {
            p.set_filter("");
            p.focus_path(path);
        }
        let listed_hidden = !p.show_hidden && p.entries().iter().any(|e| e.path == path && e.is_hidden());
        if listed_hidden {
            let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
            let key = self.keymap.keys_for(Action::ToggleHidden).unwrap_or_else(|| ":set hidden".into());
            self.info(format!("'{name}' is a hidden file: {key} shows them"));
        }
    }

    pub(crate) fn submit_input(&mut self) {
        let Some(Overlay::Input(input)) = self.overlay.take() else {
            return;
        };
        let value = input.value.trim().to_string();
        match input.purpose {
            InputPurpose::Filter => {}
            InputPurpose::FindItem { origin } => match self.panel_mut().set_search(&input.value, origin) {
                Ok(()) if input.value.is_empty() || self.panel().hovered_matches() => {}
                Ok(()) => self.notify(format!("nothing matches '{}'", input.value), Level::Warn),
                Err(e) => self.error(e),
            },
            InputPurpose::Command => self.run_command(&input.value),
            // Spaces at either end can be part of the name.
            InputPurpose::Rename(path) if !value.is_empty() => self.rename(path, &input.value),
            InputPurpose::NewFile if !value.is_empty() => {
                self.create(value.trim_end_matches('/'), value.ends_with('/'))
            }
            InputPurpose::NewDir if !value.is_empty() => self.create(&value, true),
            InputPurpose::Plugin(callback) => self.call_plugin(callback, Some(Some(input.value))),
            InputPurpose::RemotePassword(conn) => {
                self.pending_password = Some((conn.name.clone(), input.value.clone()));
                self.connect_remote(conn, Some(input.value));
            }
            InputPurpose::Grep => self.start_content_search(&value),
            InputPurpose::PreviewFind => self.find_in_preview(&value),
            InputPurpose::SavePassword(name) if !input.value.is_empty() => {
                self.confirmed(crate::app::input::overlay::Confirm::SavePassword { name, password: input.value });
            }
            InputPurpose::AddConnectionUrl if !value.is_empty() => match Connection::from_url("", &value) {
                Some(conn) => {
                    let name = conn.name.clone();
                    self.overlay = Some(Overlay::Input(InputState::new(
                        "Connection name",
                        name,
                        InputPurpose::AddConnectionName(conn),
                    )));
                }
                None => self.error(
                    "use smb://user@host/share, nfs://host/export, sftp://user@host:port/path, s3://bucket, \
                     davs://user@host/path, ftp://user@host/path or rclone://remote/path",
                ),
            },
            InputPurpose::Chmod { vfs, paths } if !value.is_empty() => self.start_chmod(vfs, paths, &value),
            InputPurpose::Find if !value.is_empty() => self.find_command(&value),
            InputPurpose::RenamePattern(targets) if !value.is_empty() => self.apply_rename_pattern(targets, &value),
            InputPurpose::Compress { items, encrypt } if !value.is_empty() => {
                self.compress_or_ask(items, &value, encrypt)
            }
            InputPurpose::CompressPassword { items, name, first } if !input.value.is_empty() => {
                self.on_compress_password(items, name, first, input.value)
            }
            InputPurpose::ArchivePassword { file, purpose } if !input.value.is_empty() => {
                self.on_archive_password(file, purpose, input.value)
            }
            InputPurpose::GitCommit(root) if !value.is_empty() => self.git_commit(root, value),
            InputPurpose::AddConnectionName(mut conn) if !value.is_empty() => {
                conn.name = value;
                self.save_connection(conn);
            }
            _ => {}
        }
    }

    pub(crate) fn submit_picker(&mut self) {
        // Enter on nothing keeps the picker open and says why, rather than
        // closing it silently.
        if let Some(Overlay::Picker(p)) = &self.overlay {
            if p.matches.is_empty() && !matches!(p.purpose, PickerPurpose::Plugin(_)) {
                let message = match (&p.purpose, p.query.is_empty()) {
                    (PickerPurpose::Find { .. }, _) if p.items.is_empty() => "still indexing…".to_string(),
                    (_, true) => "nothing to pick".to_string(),
                    (_, false) => format!("nothing matches '{}' · backspace edits, esc closes", p.query),
                };
                return self.notify(message, Level::Warn);
            }
        }
        let Some(Overlay::Picker(picker)) = self.overlay.take() else {
            return;
        };
        let selected = picker.selected().map(str::to_string);
        let selected_index = picker.selected_index();
        match picker.purpose {
            PickerPurpose::Theme { original } => match selected {
                Some(name) => {
                    self.apply_theme(&name, true);
                    self.info(format!("theme: {name} (set general.theme to keep it)"));
                }
                None => {
                    self.apply_theme(&original, false);
                }
            },
            PickerPurpose::Find { vfs, root } => {
                if let Some(rel) = selected {
                    let path = vfs.join(&root, &rel);
                    if vfs.stat(&path).is_ok_and(|e| e.is_dir()) {
                        self.cd(path);
                    } else {
                        self.reveal(path);
                    }
                }
            }
            PickerPurpose::Plugin(callback) => self.call_plugin(callback, Some(selected)),
            PickerPurpose::Grep { root, hits } => {
                if let Some(hit) = selected_index.and_then(|i| hits.get(i)) {
                    self.open_hit(&root, hit);
                }
            }
            PickerPurpose::Sort => {
                if let Some(index) = picker.selected_index() {
                    self.apply_sort_choice(index);
                }
            }
            PickerPurpose::Dupes { paths } => {
                if let Some(path) = selected_index.and_then(|i| paths.get(i)) {
                    self.reveal_local(path.clone());
                }
            }
            PickerPurpose::Trash { mut items } => {
                if let Some(i) = selected_index.filter(|&i| i < items.len()) {
                    self.restore_trashed(items.swap_remove(i));
                }
            }
            PickerPurpose::Tag { paths, tags } => {
                let tag = selected_index.and_then(|i| tags.get(i)).cloned();
                self.tag_menu_chosen(paths, tag, picker.query);
            }
            PickerPurpose::Tags { tags } => {
                if let Some(tag) = selected_index.and_then(|i| tags.get(i)).cloned() {
                    self.show_tagged(&tag);
                }
            }
            PickerPurpose::Git { target, ops } => {
                if let Some(op) = selected_index.and_then(|i| ops.get(i)).copied() {
                    self.run_git_op(op, target);
                }
            }
            PickerPurpose::Jump { dirs } => {
                if let Some(dir) = selected_index.and_then(|i| dirs.get(i)).cloned() {
                    self.jump_to(dir);
                }
            }
            PickerPurpose::History { steps } => {
                if let Some(&(back, steps)) = selected_index.and_then(|i| steps.get(i)) {
                    self.travel(back, steps);
                }
            }
            PickerPurpose::Drives { drives } => {
                if let Some(drive) = selected_index.and_then(|i| drives.get(i)).cloned() {
                    self.open_drive(drive);
                }
            }
            PickerPurpose::Layouts { names } => {
                if let Some(name) = selected_index.and_then(|i| names.get(i)) {
                    if let Err(e) = self.load_layout(name) {
                        self.error(e);
                    }
                }
            }
            PickerPurpose::Context { items } => {
                if let Some(item) = selected_index.and_then(|i| items.get(i)).copied() {
                    self.run_menu_item(item);
                }
            }
        }
    }

    /// Tab completion for the command palette and path prompts.
    pub(crate) fn complete_input(&mut self) {
        let Some(Overlay::Input(input)) = &self.overlay else {
            return;
        };
        let value = input.value.clone();
        let candidates: Vec<String> = match input.purpose {
            InputPurpose::Command => match value.split_once(' ') {
                None => {
                    let mut names: Vec<String> = COMMANDS.iter().map(|(c, _)| c.to_string()).collect();
                    names.extend(Action::ALL.iter().map(|a| a.name().to_string()));
                    if let Some(p) = &self.plugins {
                        names.extend(p.commands().into_iter().map(|(n, _)| n));
                    }
                    names.into_iter().filter(|n| n.starts_with(&value)).map(|n| format!("{n} ")).collect()
                }
                Some(("theme", arg)) => self
                    .themes
                    .names()
                    .into_iter()
                    .filter(|n| n.starts_with(arg))
                    .map(|n| format!("theme {n}"))
                    .collect(),
                Some((cmd @ ("connect" | "disconnect" | "diagnose" | "password" | "forget"), arg)) => self
                    .config
                    .connections
                    .iter()
                    .filter(|c| c.name.starts_with(arg))
                    .map(|c| format!("{cmd} {}", c.name))
                    .collect(),
                Some((cmd @ ("tag" | "untag"), arg)) => {
                    let mut names: Vec<String> = strata_core::tags::COLORS.iter().map(|c| c.to_string()).collect();
                    names.extend(self.tags.all().into_keys());
                    names.sort();
                    names.dedup();
                    names.into_iter().filter(|n| n.starts_with(arg)).map(|n| format!("{cmd} {n}")).collect()
                }
                Some(("select", arg)) => self.complete_selection(arg),
                Some(("layout", arg)) => self.complete_layout(arg),
                Some((cmd @ ("cd" | "local"), arg)) => {
                    self.complete_path(arg).into_iter().map(|p| format!("{cmd} {p}")).collect()
                }
                _ => Vec::new(),
            },
            _ => Vec::new(),
        };
        let completion = match candidates.as_slice() {
            [] => return self.notify("no completions", Level::Warn),
            [one] => one.clone(),
            many => common_prefix(many),
        };
        if completion.len() > value.len() {
            if let Some(Overlay::Input(input)) = &mut self.overlay {
                input.set(completion);
            }
        } else if candidates.len() > 1 {
            // Nothing more in common: list what Tab can't choose between.
            let names: Vec<&str> = candidates
                .iter()
                .map(|c| {
                    let name = c.trim_end_matches([' ', '/']);
                    let start = name.rfind([' ', '/']).map_or(0, |i| i + 1);
                    &c[start..]
                })
                .collect();
            let shown = names.iter().take(12).copied().collect::<Vec<_>>().join("  ");
            let more = if names.len() > 12 { format!("  … {} more", names.len() - 12) } else { String::new() };
            self.info(format!("{shown}{more}"));
        }
    }

    fn complete_path(&self, partial: &str) -> Vec<String> {
        let p = self.panel();
        let (dir_part, name_part) = match partial.rfind('/') {
            Some(i) => (&partial[..=i], &partial[i + 1..]),
            None => ("", partial),
        };
        let dir = if dir_part.is_empty() { p.cwd.clone() } else { self.resolve(dir_part) };
        // The panel's own folder is listed already; other remote folders
        // would mean a network round trip on every Tab, so they are skipped.
        let names: Vec<String> = if p.vfs.is_local() {
            let Ok(entries) = p.vfs.read_dir(&dir) else {
                return Vec::new();
            };
            entries.into_iter().filter(|e| e.is_dir()).map(|e| e.name).collect()
        } else if dir == p.cwd && p.flat.is_none() && !p.tree {
            p.dirs().filter_map(|d| d.file_name()).map(|n| n.to_string_lossy().into_owned()).collect()
        } else {
            return Vec::new();
        };
        let mut out: Vec<String> = names
            .into_iter()
            .filter(|n| n.starts_with(name_part) && (name_part.starts_with('.') || !n.starts_with('.')))
            .map(|n| format!("{dir_part}{n}/"))
            .collect();
        out.sort();
        out
    }

    pub(crate) fn save_connection(&mut self, conn: Connection) {
        if self.config.connections.iter().any(|c| c.name == conn.name) {
            return self.error(format!("a connection named '{}' already exists", conn.name));
        }
        match strata_config::Config::append_connection(&self.config_path, &conn) {
            Ok(()) => {
                self.info(format!("saved connection '{}' to {}", conn.name, self.config_path.display()));
                self.config.connections.push(conn);
                self.rebuild_sidebar();
                self.probe_connections();
            }
            Err(e) => self.error(format!("saving connection: {e:#}")),
        }
    }

    pub(crate) fn unmount(&mut self, conn: Connection) {
        if let Some(vfs) = self.nas.sessions.remove(&conn.name) {
            // Every tab's panels leave the closed session, and back must not
            // lead into it.
            let local = self.local.clone();
            for panel in self.panels.iter_mut().chain(self.tabs.iter_mut().flat_map(|t| t.panels.iter_mut())) {
                if std::sync::Arc::ptr_eq(&panel.vfs, &vfs) {
                    panel.switch_vfs(local.clone(), dirs::home_dir().unwrap_or_default());
                }
                panel.forget_vfs(&vfs);
            }
            return self.info(format!("disconnected {}", conn.name));
        }
        let Some(mounted) = conn.mounted_at() else {
            return self.notify(format!("{} is not mounted", conn.name), Level::Warn);
        };
        // Step out of the mount first, or unmounting fails with "busy".
        let home = dirs::home_dir().unwrap_or_default();
        for p in &mut self.panels {
            if p.vfs.is_local() && p.cwd.starts_with(&mounted) {
                p.cd(home.clone());
            }
        }
        crate::app::system::holders::leave(&mounted, &home);
        self.queue_external(External::Run {
            argv: conn.unmount_command(&mounted),
            cwd: Some(home),
            wait: Wait::OnFailure,
            after: After::Unmounted(mounted.clone()),
        });
    }
}

/// Drops `.` and resolves `..` without touching the disk, so `:cd ..`
/// lands on the parent's real path (symlinks are kept as typed).
fn normalize(path: &std::path::Path) -> PathBuf {
    use std::path::Component;
    let mut out = PathBuf::new();
    for c in path.components() {
        match c {
            Component::CurDir => {}
            Component::ParentDir if out.parent().is_some() => {
                out.pop();
            }
            // `..` at the root stays at the root.
            Component::ParentDir if out.has_root() => {}
            Component::ParentDir => out.push(c),
            other => out.push(other),
        }
    }
    out
}

fn common_prefix(items: &[String]) -> String {
    let first = &items[0];
    let mut len = first.len();
    for item in &items[1..] {
        len = len.min(first.bytes().zip(item.bytes()).take_while(|(a, b)| a == b).count());
    }
    while !first.is_char_boundary(len) {
        len -= 1;
    }
    first[..len].to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typed_paths_are_normalized() {
        assert_eq!(normalize(std::path::Path::new("/a/b/../c/./d")), PathBuf::from("/a/c/d"));
        assert_eq!(normalize(std::path::Path::new("/..")), PathBuf::from("/"));
    }

    #[test]
    fn common_prefix_of_candidates() {
        let items = vec!["theme nord".to_string(), "theme nightfox".to_string()];
        assert_eq!(common_prefix(&items), "theme n");
    }
}
