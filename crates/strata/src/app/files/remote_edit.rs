//! Editing files on SFTP servers and in Docker containers: download a
//! copy, open it in the editor, and upload it back if it changed.

use std::collections::HashMap;
use std::path::PathBuf;
use std::process::Command;

use strata_core::jobs::JobState;
use strata_core::ops;
use strata_core::vfs::LocalVfs;
use strata_core::{Entry, VfsRef};
use strata_plugin::Level;

use crate::app::system::external::External;
use crate::app::App;
use crate::event::AppEvent;
use crate::tui::{self, Term};

/// A remote file checked out into a private temporary folder.
pub struct RemoteEdit {
    vfs: VfsRef,
    remote: PathBuf,
    local: PathBuf,
    /// Deleted when the edit is uploaded (or abandoned).
    _dir: tempfile::TempDir,
}

#[derive(Default)]
pub struct RemoteEdits {
    /// Downloads in progress, by job id.
    downloading: HashMap<u64, RemoteEdit>,
}

impl App {
    /// Downloads a remote file, then opens it in the editor.
    pub(crate) fn edit_remote(&mut self, entry: &Entry) {
        if entry.is_dir() {
            return;
        }
        let dir = match tempfile::Builder::new().prefix("strata-edit-").tempdir() {
            Ok(d) => d,
            Err(e) => return self.error(format!("cannot create a temporary folder: {e}")),
        };
        let local = dir.path().join(&entry.name);
        let edit =
            RemoteEdit { vfs: self.panel().vfs.clone(), remote: entry.path.clone(), local: local.clone(), _dir: dir };
        let (vfs, remote) = (edit.vfs.clone(), entry.clone());
        let job = self.jobs.spawn(format!("Download {}", entry.name), move |progress| {
            ops::copy_tree(&*vfs, &remote, &LocalVfs, &local, progress)
        });
        self.remote_edits.downloading.insert(job, edit);
    }

    /// Opens the editor once a download finished.
    pub(crate) fn remote_download_finished(&mut self, job: u64, state: &JobState) {
        let Some(edit) = self.remote_edits.downloading.remove(&job) else { return };
        if *state == JobState::Done {
            self.queue_external(External::EditRemote(edit));
        }
    }

    pub(crate) fn run_remote_edit(&mut self, terminal: &mut Term, edit: RemoteEdit) {
        let before = std::fs::read(&edit.local).ok();
        let mut editor = self.editor();
        let program = editor.remove(0);
        if let Err(e) = tui::run_external(terminal, Command::new(&program).args(editor).arg(&edit.local)) {
            return self.error(format!("{program}: {e:#}"));
        }
        let after = std::fs::read(&edit.local).ok();
        if after.is_none() || after == before {
            return self.notify("no changes to upload", Level::Info);
        }
        if edit.vfs.read_only() {
            return self.notify("archives are read-only: your changes were not saved", Level::Warn);
        }
        self.upload_edit(edit);
    }

    fn upload_edit(&mut self, edit: RemoteEdit) {
        let name = edit.remote.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let tx = self.tx.clone();
        self.jobs.spawn(format!("Upload {name}"), move |progress| {
            let entry = LocalVfs::entry_for(&edit.local)?;
            // `edit` (and its temporary folder) lives until the upload ends,
            // and longer when it holds the only copy of the changes.
            let result = ops::copy_tree(&LocalVfs, &entry, &*edit.vfs, &edit.remote, progress);
            if result.is_err() {
                let message = format!("not uploaded: your edited copy is {}", edit.local.display());
                let _ = edit._dir.keep();
                let _ = tx.send(AppEvent::Notify { message, level: Level::Warn });
            }
            result
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edits_survive_a_failed_upload() {
        let dir = tempfile::tempdir().unwrap();
        // Read-only, so the upload fails like one to a server that went away.
        let vfs = crate::app::test_archive(dir.path(), &["notes.txt"]);
        let mut app = crate::app::test_app(&[dir.path()]);
        let checkout = tempfile::tempdir_in(dir.path()).unwrap();
        let local = checkout.path().join("notes.txt");
        std::fs::write(&local, "an hour of work").unwrap();
        app.upload_edit(RemoteEdit { vfs, remote: "/notes.txt".into(), local: local.clone(), _dir: checkout });
        crate::app::finish_jobs(&mut app);
        assert_eq!(std::fs::read_to_string(&local).ok().as_deref(), Some("an hour of work"));
        let told = app.notifications.iter().any(|n| n.message.contains(&*local.to_string_lossy()));
        assert!(told, "the message says where the edits are");
    }
}
