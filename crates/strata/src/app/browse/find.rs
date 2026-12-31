//! `:find` and `:flatten`: flat listings of everything below the focused
//! folder that matches a query, shown in the panel itself so every file
//! operation works on the results.

use std::path::PathBuf;

use strata_core::find::{Query, LIMIT};
use strata_plugin::{Level, PluginValue};

use crate::app::browse::panel::{Flat, FlatSource};
use crate::app::input::overlay::{InputPurpose, InputState, Overlay};
use crate::app::App;
use crate::event::AppEvent;

pub const FIND_USAGE: &str = "find [glob…] [--size +100M|-1K] [--mtime -7d|+1y] [--type f|d|l] [--ext a,b] \
                              [--tag t] [--depth n] [--empty] [--all]";

impl App {
    /// `:find <query>` lists matches below the focused folder.
    pub(crate) fn find_command(&mut self, args: &str) {
        if args.is_empty() {
            return self.find_prompt();
        }
        if !self.panel().vfs.is_local() {
            return self.notify("finding works on local folders", Level::Warn);
        }
        let mut query = match Query::parse(args) {
            Ok(q) => q,
            Err(e) => return self.error(format!("find: {e:#} — usage: {FIND_USAGE}")),
        };
        if !query.tags.is_empty() {
            query.tagged = Some(self.tags.with_all(&query.tags));
        }
        self.show_flat(format!("find {args}"), FlatSource::Walk(query));
    }

    pub(crate) fn find_prompt(&mut self) {
        let current = match self.panel().flat.as_ref().map(|f| f.title.as_str()) {
            Some(title) => title.strip_prefix("find ").unwrap_or("").to_string(),
            None => String::new(),
        };
        let input =
            InputState::new("Find (*.log --size +10M --mtime -7d --type f --tag red)", current, InputPurpose::Find);
        self.overlay = Some(Overlay::Input(input));
    }

    /// `:flatten` lists every file below the folder; again goes back.
    pub(crate) fn toggle_flatten(&mut self) {
        if self.panel().flat.is_some() {
            return self.leave_flat();
        }
        if !self.panel().vfs.is_local() {
            return self.notify("flattening works on local folders", Level::Warn);
        }
        self.show_flat("flatten".into(), FlatSource::Walk(Query::files()));
    }

    /// Asks for part of a name and moves to the items matching it.
    pub(crate) fn find_item_prompt(&mut self) {
        let origin = self.panel().cursor;
        self.overlay = Some(Overlay::Input(InputState::new("Go to item", "", InputPurpose::FindItem { origin })));
    }

    /// Moves to the next or previous item matching the last `find_item`.
    pub(crate) fn find_again(&mut self, forward: bool) {
        if !self.panel().is_searching() {
            return self.find_item_prompt();
        }
        match self.panel_mut().next_match(forward) {
            Some((n, total)) => self.info(format!("match {n} of {total}")),
            None => self.notify("no matches", Level::Warn),
        }
    }

    /// Lists the files changed in git below the focused folder.
    pub(crate) fn list_git_changes(&mut self) {
        if !self.panel().vfs.is_local() {
            return self.notify("git works on local folders", Level::Warn);
        }
        let (id, cwd, tx) = (self.panel().id, self.panel().cwd.clone(), self.tx.clone());
        std::thread::spawn(move || {
            let files = strata_core::git::changed_files(&cwd);
            let _ = tx.send(AppEvent::Then(Box::new(move |app: &mut App| {
                // The user may have moved on while git was running.
                if app.panel().id != id || app.panel().cwd != cwd {
                    return;
                }
                match files {
                    None => app.notify("not inside a git repository", Level::Warn),
                    Some(files) if files.is_empty() => app.info("nothing changed in git here"),
                    Some(files) => app.show_paths("git changes".into(), files),
                }
            })));
        });
    }

    /// Shows `paths` as a flat listing (plugins, tags).
    pub(crate) fn show_paths(&mut self, title: String, paths: Vec<PathBuf>) {
        if paths.is_empty() {
            return self.info(format!("{title}: nothing to show"));
        }
        if !self.panel().vfs.is_local() {
            let local = self.local.clone();
            let home = dirs::home_dir().unwrap_or_default();
            self.panel_mut().switch_vfs(local, home);
        }
        self.show_flat(title, FlatSource::Paths(paths));
    }

    fn show_flat(&mut self, title: String, source: FlatSource) {
        self.view = crate::app::View::Files;
        self.focus = crate::app::Focus::Panels;
        self.panel_mut().set_flat(Some(Flat { title, source, truncated: false, announced: false }));
        self.invalidate_preview();
    }

    /// Back from a flat listing to the folder itself.
    pub(crate) fn leave_flat(&mut self) {
        let hovered = self.panel().hovered().map(|e| e.path.clone());
        self.panel_mut().set_flat(None);
        // Keep the cursor near what was hovered: on it, or on the folder
        // that contains it.
        let cwd = self.panel().cwd.clone();
        if let Some(rel) = hovered.as_ref().and_then(|h| h.strip_prefix(&cwd).ok()) {
            if let Some(first) = rel.components().next() {
                let name = first.as_os_str().to_string_lossy().into_owned();
                self.panel_mut().focus_name(&name);
            }
        }
        self.invalidate_preview();
    }

    /// Reports a finished flat listing, once per listing.
    pub(crate) fn on_flat_listed(&mut self) {
        let Some(flat) = self.panel_mut().flat.as_mut().filter(|f| !f.announced) else { return };
        flat.announced = true;
        let flat = flat.clone();
        let count = self.panel().len();
        if flat.truncated {
            self.notify(format!("{}: showing the first {LIMIT} matches", flat.title), Level::Warn);
        } else if count == 0 {
            self.info(format!("{}: no matches", flat.title));
        }
        let data = PluginValue::map([
            ("title", PluginValue::str(flat.title)),
            ("count", PluginValue::Int(count as i64)),
            ("truncated", PluginValue::Bool(flat.truncated)),
        ]);
        self.emit_plugin_event_with("find", data);
    }
}
