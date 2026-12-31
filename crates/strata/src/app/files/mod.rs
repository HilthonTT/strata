//! Operations on files: links, permissions, archives, syncing, duplicates,
//! renaming, undo and retrying as root.

pub mod archives;
mod clipboard;
pub mod dupes;
mod elevate;
pub mod fileops;
pub mod remote_edit;
pub mod rename_pattern;
pub mod sync;
pub mod undo;
