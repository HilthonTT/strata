//! The tree view's listing: expanded folders nested in their parents.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use strata_core::sort::{sort_entries, SortOptions};
use strata_core::{Entry, Vfs};

/// Most entries a tree listing shows, so expanding a huge folder cannot
/// stall the panel.
pub(super) const TREE_LIMIT: usize = 20_000;

/// Lists `root` and, depth first, every expanded folder below it. Folders
/// that cannot be read are shown collapsed. Returns the entries in tree
/// order, their depths and whether the listing stopped at [`TREE_LIMIT`].
/// Each folder is sorted as it is read, so a cut-off folder shows its
/// first items, and the items after it at the levels above stay listed.
pub(super) fn build_tree(
    vfs: &dyn Vfs,
    root: &Path,
    expanded: &HashSet<PathBuf>,
    sort: SortOptions,
) -> (Result<Vec<Entry>, String>, Vec<u16>, bool) {
    let sorted = |mut entries: Vec<Entry>| {
        sort_entries(&mut entries, sort);
        entries
    };
    let top = match vfs.read_dir(root) {
        Ok(top) => sorted(top),
        Err(e) => return (Err(format!("{e:#}")), Vec::new(), false),
    };
    let (mut entries, mut depths) = (Vec::new(), Vec::new());
    let mut stack: Vec<(Entry, u16)> = top.into_iter().rev().map(|e| (e, 0)).collect();
    while let Some((entry, depth)) = stack.pop() {
        if entries.len() >= TREE_LIMIT {
            // Skip the rest of this folder, but not what follows it.
            stack.push((entry, depth));
            while let Some((entry, d)) = stack.pop() {
                if d < depth {
                    entries.push(entry);
                    depths.push(d);
                }
            }
            return (Ok(entries), depths, true);
        }
        // Only folders the user opened are read, one level per expansion,
        // so links that loop back cannot recurse on their own.
        let open = entry.is_dir() && expanded.contains(&entry.path);
        let path = entry.path.clone();
        entries.push(entry);
        depths.push(depth);
        if open {
            if let Ok(children) = vfs.read_dir(&path) {
                stack.extend(sorted(children).into_iter().rev().map(|c| (c, depth + 1)));
            }
        }
    }
    (Ok(entries), depths, false)
}

/// Sorts a tree listing within each folder, keeping children under their
/// parent.
pub(super) fn sort_tree(items: Vec<(Entry, u16)>, sort: SortOptions) -> Vec<(Entry, u16)> {
    let Some(base) = items.first().map(|(_, d)| *d) else {
        return items;
    };
    // Each group is one sibling followed by everything nested in it.
    let mut groups: Vec<Vec<(Entry, u16)>> = Vec::new();
    for item in items {
        match groups.last_mut() {
            Some(group) if item.1 > base => group.push(item),
            _ => groups.push(vec![item]),
        }
    }
    let mut heads: Vec<Entry> = groups.iter().map(|g| g[0].0.clone()).collect();
    sort_entries(&mut heads, sort);
    let order: HashMap<PathBuf, usize> = heads.into_iter().enumerate().map(|(i, e)| (e.path, i)).collect();
    groups.sort_by_key(|g| order.get(&g[0].0.path).copied().unwrap_or(usize::MAX));
    let mut out = Vec::new();
    for mut group in groups {
        let children = group.split_off(1);
        out.extend(group);
        out.extend(sort_tree(children, sort));
    }
    out
}
