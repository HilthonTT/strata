use super::*;
use std::sync::Arc;
use strata_core::vfs::LocalVfs;

fn panel_in(dir: &Path) -> Panel {
    Panel::new(Arc::new(LocalVfs), dir.to_path_buf(), SortOptions::default(), false, None)
}

/// Waits for a listing that took too long to show at once, as asking git
/// can on a busy machine.
fn settle(p: &mut Panel) {
    let started = std::time::Instant::now();
    while p.loading {
        assert!(started.elapsed() < Duration::from_secs(20), "the listing never arrived");
        p.poll_listing();
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn globs() {
    assert!(strata_core::util::glob_match("*.rs", "main.RS"));
    assert!(strata_core::util::glob_match("a?c", "abc"));
    assert!(!strata_core::util::glob_match("*.rs", "main.rsx"));
}

#[test]
fn photo_folders_open_as_a_grid() {
    let dir = tempfile::tempdir().unwrap();
    let photos = dir.path().join("photos");
    std::fs::create_dir(&photos).unwrap();
    for name in ["a.jpg", "b.png", "c.mp4", "notes.txt"] {
        std::fs::write(photos.join(name), "").unwrap();
    }
    let mut p = panel_in(dir.path()).with_auto_grid(true);
    assert!(!p.is_grid(), "a folder of folders stays a list");
    assert!(p.cd(photos.clone()));
    assert!(p.is_grid());

    p.set_grid(false);
    assert!(!p.is_grid(), "toggling wins over the guess");
    assert!(p.parent() && p.cd(photos.clone()));
    assert!(p.is_grid(), "the choice is forgotten on leaving");

    p.set_tree(true);
    assert!(!p.is_grid(), "the tree replaces the grid");
    p.set_grid(true);
    assert!(p.is_grid() && !p.tree);

    let mut manual = panel_in(dir.path());
    manual.set_grid(true);
    assert!(manual.cd(photos) && manual.is_grid(), "without auto_grid the choice stays");
    assert!(manual.parent() && manual.is_grid());
}

#[test]
fn grids_scroll_by_whole_rows() {
    let dir = tempfile::tempdir().unwrap();
    for i in 0..23 {
        std::fs::write(dir.path().join(format!("{i:02}.jpg")), "").unwrap();
    }
    let mut p = panel_in(dir.path()).with_auto_grid(true);
    assert!(p.is_grid());
    p.scroll_grid_into_view(4, 2);
    assert_eq!((p.offset, p.page, p.row_step()), (0, 8, 4));
    p.move_by(p.row_step() as isize * 2);
    p.scroll_grid_into_view(4, 2);
    assert_eq!((p.cursor, p.offset), (8, 4), "the row with the cursor comes into view");
    p.move_to(usize::MAX);
    p.scroll_grid_into_view(4, 2);
    assert_eq!((p.cursor, p.offset), (22, 16), "the last two rows fill the grid");
    p.move_to(1);
    p.scroll_grid_into_view(4, 2);
    assert_eq!(p.offset, 0);
}

#[test]
fn navigation_and_marks() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir(dir.path().join("sub")).unwrap();
    std::fs::write(dir.path().join("b.txt"), "").unwrap();
    std::fs::write(dir.path().join(".hidden"), "").unwrap();
    let mut p = panel_in(dir.path());
    assert_eq!(p.len(), 2, "hidden files are not shown");
    assert_eq!(p.hovered().unwrap().name, "sub", "directories first");

    assert!(p.cd(dir.path().join("sub")));
    assert!(p.parent());
    assert_eq!(p.hovered().unwrap().name, "sub", "cursor returns to the child");

    p.move_by(1);
    p.toggle_mark();
    assert_eq!(p.targets(), vec![dir.path().join("b.txt")]);
    p.set_filter("bt");
    assert_eq!(p.len(), 1);
    p.set_filter("");
    assert_eq!(p.hovered().unwrap().name, "b.txt", "clearing the filter keeps the cursor");
    assert!(p.travel(true, 1));
}

#[test]
fn filters_take_globs_and_regexes_and_survive_bad_ones() {
    let dir = tempfile::tempdir().unwrap();
    for n in ["a.jpg", "b.png", "c.txt", "v1.md", "v22.md"] {
        std::fs::write(dir.path().join(n), "").unwrap();
    }
    let mut p = panel_in(dir.path());
    let names = |p: &Panel| (0..p.len()).map(|r| p.entry_at(r).unwrap().name.clone()).collect::<Vec<_>>();
    p.set_filter("*.{jpg,png}");
    assert_eq!(names(&p), ["a.jpg", "b.png"]);
    p.set_filter(r"re:^v\d{2}");
    assert_eq!(names(&p), ["v22.md"]);
    assert_eq!(p.visible[0].1, [0, 1, 2], "the regex match is highlighted");
    p.set_filter(r"re:^v\d{2}(");
    assert!(p.filter_error.as_deref().is_some_and(|e| e.starts_with("bad regex")));
    assert_eq!(names(&p), ["v22.md"], "a bad regex keeps the last good matches");
    p.set_filter("");
    assert!(p.filter_error.is_none());
    p.set_filter("re:(");
    assert_eq!(p.len(), 5, "nothing valid typed yet: everything stays listed");

    p.set_filter("");
    assert_eq!(p.mark_matching("*.md"), Ok(2));
    assert_eq!(p.mark_matching("re:^[ab]\\."), Ok(2));
    assert_eq!(p.mark_matching("c.txt"), Ok(1));
    assert_eq!(p.marked.len(), 5);
    assert!(p.mark_matching("re:(").is_err());
}

#[test]
fn changing_folder_is_recorded_for_the_jump_list() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir(dir.path().join("sub")).unwrap();
    let mut p = panel_in(dir.path());
    assert!(p.take_visits().is_empty(), "opening a panel is not a visit");
    p.cd(dir.path().join("sub"));
    p.cd(dir.path().join("sub"));
    p.parent();
    p.travel(true, 1);
    assert!(!p.cd(dir.path().join("missing")));
    let sub = dir.path().join("sub");
    assert_eq!(p.take_visits(), [sub.clone(), dir.path().to_path_buf(), sub]);
    assert!(p.take_visits().is_empty());
}

#[test]
fn history_keeps_the_cursor_and_crosses_filesystems() {
    let dir = tempfile::tempdir().unwrap();
    for d in ["a", "b", "c"] {
        std::fs::create_dir(dir.path().join(d)).unwrap();
    }
    let mut p = panel_in(dir.path());
    p.move_to(2);
    assert!(p.cd(dir.path().join("c")));
    assert!(p.cd(dir.path().join("a")));
    assert!(p.travel(true, 1));
    assert_eq!(p.cwd, dir.path().join("c"));
    assert!(p.travel(true, 1));
    assert_eq!(p.hovered().unwrap().name, "c", "back puts the cursor where it was");
    assert!(!p.travel(true, 1), "nothing older");
    assert!(p.travel(false, 2));
    assert_eq!(p.cwd, dir.path().join("a"), "forward goes several places at once");

    // Another filesystem: back returns to the local folder.
    let local = p.vfs.clone();
    let other: VfsRef = Arc::new(LocalVfs);
    p.switch_vfs(other.clone(), dir.path().join("b"));
    assert!(p.travel(true, 1));
    assert!(Arc::ptr_eq(&p.vfs, &local));
    assert_eq!(p.cwd, dir.path().join("a"));
    assert_eq!(p.history().1.len(), 1, "the other filesystem is forward");
    p.forget_vfs(&other);
    assert!(p.history().1.is_empty(), "a closed connection leaves the history");

    // Folders that are gone are skipped.
    std::fs::remove_dir(dir.path().join("c")).unwrap();
    assert!(p.travel(true, 1));
    assert_eq!(p.cwd, dir.path());
}

#[test]
fn history_steps_count_vanished_places() {
    let dir = tempfile::tempdir().unwrap();
    for d in ["a", "b", "c"] {
        std::fs::create_dir(dir.path().join(d)).unwrap();
    }
    let mut p = panel_in(dir.path());
    for d in ["a", "b", "c"] {
        assert!(p.cd(dir.path().join(d)));
    }
    // Back is [root, a, b]; the picker lists b (1), a (2), root (3).
    std::fs::remove_dir(dir.path().join("b")).unwrap();
    assert!(p.travel(true, 2), "row 2 of the picker");
    assert_eq!(p.cwd, dir.path().join("a"), "the vanished place still counts as a step");
}

#[test]
fn visual_mode_marks_a_range() {
    let dir = tempfile::tempdir().unwrap();
    for n in ["a", "b", "c", "d"] {
        std::fs::write(dir.path().join(n), "").unwrap();
    }
    let mut p = panel_in(dir.path());
    p.toggle_visual(false);
    p.move_by(2);
    assert_eq!(p.marked.len(), 3);
    p.toggle_visual(false);
    assert_eq!(p.marked.len(), 3, "leaving visual mode keeps marks");
}

#[test]
fn flat_listings_show_relative_paths_and_leave_on_cd() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(dir.path().join("a/b")).unwrap();
    std::fs::write(dir.path().join("a/b/deep.txt"), "").unwrap();
    std::fs::write(dir.path().join("top.txt"), "").unwrap();
    let mut p = panel_in(dir.path());
    p.set_flat(Some(Flat {
        title: "flatten".into(),
        source: FlatSource::Walk(Query::files()),
        truncated: false,
        announced: false,
    }));
    let labels: Vec<String> = (0..p.len()).map(|r| p.label(p.entry_at(r).unwrap()).into_owned()).collect();
    assert_eq!(labels, ["a/b/deep.txt", "top.txt"]);
    p.set_filter("deep");
    assert_eq!(p.len(), 1);
    assert_eq!(p.hovered().unwrap().name, "deep.txt", "entries keep their real names");
    p.reload();
    assert_eq!(p.hovered().unwrap().name, "deep.txt", "the cursor stays on the same item");
    assert!(p.cd(dir.path().join("a")));
    assert!(p.flat.is_none());
    assert_eq!(p.hovered().unwrap().name, "b");

    let fixed = vec![dir.path().join("top.txt"), dir.path().join("missing")];
    p.set_flat(Some(Flat { title: "x".into(), source: FlatSource::Paths(fixed), truncated: false, announced: false }));
    assert_eq!(p.len(), 1, "paths that do not exist are left out");
}

fn rows(p: &Panel) -> Vec<(u16, String)> {
    (0..p.len()).map(|r| (p.depth_at(r), p.entry_at(r).unwrap().name.clone())).collect()
}

#[test]
fn tree_view_expands_folders_in_place() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    std::fs::create_dir_all(root.join("b/inner")).unwrap();
    std::fs::create_dir(root.join(".git")).unwrap();
    std::fs::write(root.join("b/z.txt"), "").unwrap();
    std::fs::write(root.join("b/a.txt"), "").unwrap();
    std::fs::write(root.join("b/.secret"), "").unwrap();
    std::fs::write(root.join("b/inner/deep.txt"), "").unwrap();
    std::fs::write(root.join("a.txt"), "").unwrap();
    let mut p = panel_in(root);
    p.set_tree(true);
    assert_eq!(rows(&p), [(0, "b".into()), (0, "a.txt".into())]);

    assert!(p.toggle_expand(), "b is hovered");
    assert_eq!(
        rows(&p),
        [(0, "b".into()), (1, "inner".into()), (1, "a.txt".into()), (1, "z.txt".into()), (0, "a.txt".into())],
        "children are sorted, folders first, under their parent; hidden ones are left out"
    );
    p.move_by(1);
    assert!(p.toggle_expand(), "inner");
    assert_eq!(p.len(), 6);
    assert_eq!(p.hovered().unwrap().name, "inner", "the cursor stays put");
    assert_eq!(p.target_dir(), root.join("b/inner"), "new items go inside an expanded folder");
    p.move_by(1);
    assert_eq!((p.depth_at(p.cursor), p.hovered().unwrap().name.as_str()), (2, "deep.txt"));
    assert_eq!(p.target_dir(), root.join("b/inner"), "or next to the hovered item");

    p.sort.reverse = true;
    p.resort();
    assert_eq!(p.hovered().unwrap().name, "deep.txt", "resorting keeps the cursor");
    assert_eq!(rows(&p)[0], (0, "b".into()));
    assert_eq!(rows(&p)[3], (1, "z.txt".into()), "files reversed below their folder");
    p.sort.reverse = false;
    p.resort();

    // Hidden entries and their contents appear only with hidden files shown.
    p.show_hidden = true;
    p.expanded.insert(root.join(".git"));
    p.reload();
    assert!(rows(&p).contains(&(1, ".secret".into())));
    p.show_hidden = false;
    p.refilter();
    assert!(!rows(&p).iter().any(|(_, n)| n.starts_with('.')));

    // h: leave the file for its folder, then collapse it.
    p.focus_path(&root.join("b/inner/deep.txt"));
    assert!(p.collapse_or_up());
    assert_eq!(p.hovered().unwrap().name, "inner");
    assert!(p.collapse_or_up());
    assert_eq!(p.len(), 5);
    p.focus_path(&root.join("a.txt"));
    assert!(!p.collapse_or_up(), "top-level items leave it to the caller");

    // Filtering matches relative paths, and leaving the tree keeps the top-level folder.
    p.expanded.insert(root.join("b/inner"));
    p.reload();
    p.set_filter("deep");
    assert_eq!(p.label(p.hovered().unwrap()), "b/inner/deep.txt");
    p.set_filter("");
    p.focus_path(&root.join("b/inner/deep.txt"));
    p.collapse_all();
    assert_eq!(rows(&p), [(0, "b".into()), (0, "a.txt".into())]);
    assert_eq!(p.hovered().unwrap().name, "b");
    p.toggle_expand();
    p.move_by(2);
    p.set_tree(false);
    assert_eq!(p.hovered().unwrap().name, "b", "back in the list, on the folder that held the item");
    assert!(p.expanded.is_empty());
}

#[test]
fn tree_view_survives_cd_and_vanishing_folders() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(dir.path().join("sub/x")).unwrap();
    let mut p = panel_in(dir.path());
    p.set_tree(true);
    p.toggle_expand();
    assert_eq!(p.len(), 2);
    std::fs::remove_dir_all(dir.path().join("sub")).unwrap();
    p.reload();
    assert_eq!(p.len(), 0);
    assert!(p.expanded.is_empty(), "gone folders are forgotten");
    std::fs::create_dir_all(dir.path().join("sub/x")).unwrap();
    p.reload();
    p.toggle_expand();
    assert!(p.cd(dir.path().join("sub")));
    assert!(p.tree && p.expanded.is_empty(), "a new root starts collapsed");
    assert_eq!(rows(&p), [(0, "x".into())]);
}

#[test]
fn gitignored_items_hide_in_lists_trees_and_flat_listings() {
    if !strata_core::nas::which("git") {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    std::process::Command::new("git").arg("-C").arg(root).args(["init", "-q"]).output().unwrap();
    std::fs::write(root.join(".gitignore"), "target/\n*.log\n").unwrap();
    std::fs::create_dir_all(root.join("target/debug")).unwrap();
    std::fs::create_dir_all(root.join("src")).unwrap();
    for f in ["target/debug/out", "src/main.rs", "src/build.log", "notes.log", "readme.md"] {
        std::fs::write(root.join(f), "").unwrap();
    }
    let names = |p: &Panel| (0..p.len()).map(|r| p.label(p.entry_at(r).unwrap()).into_owned()).collect::<Vec<_>>();
    let mut p = panel_in(root).with_gitignored_hidden(true);
    settle(&mut p);
    assert_eq!(names(&p), ["src", "readme.md"]);
    p.set_hide_gitignored(false);
    assert_eq!(names(&p), ["src", "target", "notes.log", "readme.md"]);

    p.set_hide_gitignored(true);
    settle(&mut p);
    p.set_tree(true);
    settle(&mut p);
    p.toggle_expand();
    settle(&mut p);
    assert_eq!(names(&p), ["src", "src/main.rs", "readme.md"], "ignored children of expanded folders too");

    p.set_tree(false);
    settle(&mut p);
    p.set_flat(Some(Flat {
        title: "flatten".into(),
        source: FlatSource::Walk(Query::files()),
        truncated: false,
        announced: false,
    }));
    settle(&mut p);
    assert_eq!(p.len(), 2, "src/main.rs and readme.md");
    assert!(!names(&p).iter().any(|n| n.ends_with(".log") || n.starts_with("target")), "{:?}", names(&p));
}

/// Pretends to be remote so listings go through the background path.
#[derive(Debug)]
struct Remote(LocalVfs);

impl strata_core::Vfs for Remote {
    fn scheme(&self) -> &'static str {
        "test"
    }
    fn label(&self) -> String {
        "test".into()
    }
    fn home(&self) -> PathBuf {
        self.0.home()
    }
    fn read_dir(&self, path: &Path) -> anyhow::Result<Vec<Entry>> {
        self.0.read_dir(path)
    }
    fn stat(&self, path: &Path) -> anyhow::Result<Entry> {
        self.0.stat(path)
    }
    fn create_dir(&self, path: &Path) -> anyhow::Result<()> {
        self.0.create_dir(path)
    }
    fn create_file(&self, path: &Path) -> anyhow::Result<()> {
        self.0.create_file(path)
    }
    fn remove_file(&self, path: &Path) -> anyhow::Result<()> {
        self.0.remove_file(path)
    }
    fn remove_dir(&self, path: &Path) -> anyhow::Result<()> {
        self.0.remove_dir(path)
    }
    fn rename(&self, from: &Path, to: &Path) -> anyhow::Result<()> {
        self.0.rename(from, to)
    }
    fn reader(&self, path: &Path) -> anyhow::Result<Box<dyn std::io::Read + Send>> {
        self.0.reader(path)
    }
    fn writer(&self, path: &Path) -> anyhow::Result<Box<dyn std::io::Write + Send>> {
        self.0.writer(path)
    }
}

#[test]
fn remote_listings_arrive_in_the_background_and_stale_ones_are_ignored() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir(dir.path().join("sub")).unwrap();
    std::fs::write(dir.path().join("sub/inner.txt"), "").unwrap();
    let (tx, rx) = std::sync::mpsc::channel();
    let vfs: VfsRef = Arc::new(Remote(LocalVfs));
    let mut p = Panel::new(vfs, dir.path().to_path_buf(), SortOptions::default(), false, Some(tx));
    assert!(p.loading);
    assert_eq!(p.len(), 0, "nothing is listed synchronously");

    let first = rx.recv().unwrap();
    // Navigate before the first listing is applied: it becomes stale.
    assert!(p.cd(dir.path().join("sub")));
    assert!(!p.apply_listing(first));
    assert!(p.apply_listing(rx.recv().unwrap()));
    assert!(!p.loading);
    assert_eq!(p.hovered().unwrap().name, "inner.txt");

    // Going back up focuses the folder we came from once it is listed.
    assert!(p.parent());
    assert!(p.apply_listing(rx.recv().unwrap()));
    assert_eq!(p.hovered().unwrap().name, "sub");
}

#[test]
fn remote_trees_are_built_in_the_background() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir(dir.path().join("sub")).unwrap();
    std::fs::write(dir.path().join("sub/inner.txt"), "").unwrap();
    let (tx, rx) = std::sync::mpsc::channel();
    let vfs: VfsRef = Arc::new(Remote(LocalVfs));
    let mut p = Panel::new(vfs, dir.path().to_path_buf(), SortOptions::default(), false, Some(tx));
    assert!(p.apply_listing(rx.recv().unwrap()));
    p.set_tree(true);
    assert!(p.apply_listing(rx.recv().unwrap()));
    p.toggle_expand();
    assert!(p.loading);
    assert!(p.apply_listing(rx.recv().unwrap()));
    assert_eq!(rows(&p), [(0, "sub".into()), (1, "inner.txt".into())]);
}

/// A local folder that takes a while to list (a slow disk or mount).
#[derive(Debug)]
struct Slow(LocalVfs);

impl strata_core::Vfs for Slow {
    fn scheme(&self) -> &'static str {
        "local"
    }
    fn label(&self) -> String {
        "local".into()
    }
    fn is_local(&self) -> bool {
        true
    }
    fn home(&self) -> PathBuf {
        self.0.home()
    }
    fn read_dir(&self, path: &Path) -> anyhow::Result<Vec<Entry>> {
        std::thread::sleep(LOCAL_WAIT * 3);
        self.0.read_dir(path)
    }
    fn stat(&self, path: &Path) -> anyhow::Result<Entry> {
        self.0.stat(path)
    }
    fn create_dir(&self, path: &Path) -> anyhow::Result<()> {
        self.0.create_dir(path)
    }
    fn create_file(&self, path: &Path) -> anyhow::Result<()> {
        self.0.create_file(path)
    }
    fn remove_file(&self, path: &Path) -> anyhow::Result<()> {
        self.0.remove_file(path)
    }
    fn remove_dir(&self, path: &Path) -> anyhow::Result<()> {
        self.0.remove_dir(path)
    }
    fn rename(&self, from: &Path, to: &Path) -> anyhow::Result<()> {
        self.0.rename(from, to)
    }
    fn reader(&self, path: &Path) -> anyhow::Result<Box<dyn std::io::Read + Send>> {
        self.0.reader(path)
    }
    fn writer(&self, path: &Path) -> anyhow::Result<Box<dyn std::io::Write + Send>> {
        self.0.writer(path)
    }
}

#[test]
fn slow_local_listings_do_not_block_and_keep_the_requested_focus() {
    let dir = tempfile::tempdir().unwrap();
    for name in ["a.txt", "b.txt", "c.txt"] {
        std::fs::write(dir.path().join(name), "").unwrap();
    }
    let vfs: VfsRef = Arc::new(Slow(LocalVfs));
    let started = std::time::Instant::now();
    let mut p = Panel::new(vfs, dir.path().to_path_buf(), SortOptions::default(), false, None);
    assert!(started.elapsed() < LOCAL_WAIT * 2, "the UI only waits briefly");
    assert!(p.loading);
    assert_eq!(p.len(), 0);

    p.focus_path(&dir.path().join("b.txt"));
    while !p.poll_listing() {
        assert!(started.elapsed() < Duration::from_secs(5), "the listing never arrived");
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(!p.loading);
    assert_eq!(p.len(), 3);
    assert_eq!(p.hovered().unwrap().name, "b.txt");
}

#[test]
fn visual_mode_starts_from_the_same_item_after_a_reload() {
    let dir = tempfile::tempdir().unwrap();
    for n in ["b", "c", "d"] {
        std::fs::write(dir.path().join(n), "").unwrap();
    }
    let mut p = panel_in(dir.path());
    p.toggle_visual(false);
    p.move_by(1);
    std::fs::write(dir.path().join("a"), "").unwrap();
    p.reload();
    p.move_by(1);
    let marked = p.targets();
    assert_eq!(marked, ["b", "c", "d"].map(|n| dir.path().join(n)), "a was never selected");
}

#[test]
fn showing_gitignored_items_keeps_the_cursor() {
    let dir = tempfile::tempdir().unwrap();
    for n in ["a.log", "b", "c"] {
        std::fs::write(dir.path().join(n), "").unwrap();
    }
    let mut p = panel_in(dir.path());
    p.hide_gitignored = true;
    p.ignored.insert(dir.path().join("a.log"));
    p.refilter();
    p.move_to(1);
    assert_eq!(p.hovered().unwrap().name, "c");
    p.set_hide_gitignored(false);
    assert_eq!(p.hovered().unwrap().name, "c");
}

#[test]
fn marks_outside_the_filter_count_in_order_too() {
    let dir = tempfile::tempdir().unwrap();
    for n in ["a", "b", "c"] {
        std::fs::write(dir.path().join(n), "").unwrap();
    }
    let mut p = panel_in(dir.path());
    p.sort.reverse = true;
    p.resort();
    p.mark_all();
    p.set_filter("b");
    let names: Vec<String> = p.targets_in_order().into_iter().map(|e| e.name).collect();
    assert_eq!(p.targets().len(), 3);
    assert_eq!(names, ["b", "c", "a"]);
}

#[test]
fn visual_mode_adds_to_what_is_marked() {
    let dir = tempfile::tempdir().unwrap();
    for n in ["a", "b", "c", "d", "e"] {
        std::fs::write(dir.path().join(n), "").unwrap();
    }
    let mut p = panel_in(dir.path());
    p.toggle_mark();
    p.move_to(2);
    p.toggle_visual(false);
    p.move_by(2);
    assert_eq!(p.marked.len(), 4, "a, then c to e");
    p.move_by(-1);
    assert_eq!(p.marked.len(), 3, "the range shrinks, a stays");
    p.mark_all();
    p.move_by(1);
    assert_eq!(p.marked.len(), 5, "marking everything ends the range");
}

#[test]
fn moving_during_a_background_listing_is_not_undone_by_it() {
    let dir = tempfile::tempdir().unwrap();
    for n in ["a", "b", "c"] {
        std::fs::write(dir.path().join(n), "").unwrap();
    }
    let (tx, rx) = mpsc::channel();
    let mut p = Panel::new(Arc::new(LocalVfs), dir.path().into(), SortOptions::default(), false, Some(tx));
    p.set_flat(Some(Flat {
        title: "all".into(),
        source: FlatSource::Walk(Query::files()),
        truncated: false,
        announced: false,
    }));
    assert!(p.apply_listing(rx.recv().unwrap()));
    p.reload();
    p.move_by(2);
    assert!(p.loading);
    assert!(p.apply_listing(rx.recv().unwrap()));
    assert_eq!(p.hovered().unwrap().name, "c");
}

#[test]
fn going_to_the_folder_itself_leaves_search_results() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir(dir.path().join("sub")).unwrap();
    std::fs::write(dir.path().join("sub/x"), "").unwrap();
    let mut p = panel_in(dir.path());
    p.set_flat(Some(Flat {
        title: "picked".into(),
        source: FlatSource::Paths(vec![dir.path().join("sub/x")]),
        truncated: false,
        announced: false,
    }));
    assert!(p.cd(dir.path().to_path_buf()));
    assert!(p.flat.is_none());
    assert_eq!(p.hovered().unwrap().name, "sub");
}

#[test]
fn rows_of_a_grid_keep_the_column() {
    let dir = tempfile::tempdir().unwrap();
    for i in 0..10 {
        std::fs::write(dir.path().join(format!("{i:02}.jpg")), "").unwrap();
    }
    let mut p = panel_in(dir.path()).with_auto_grid(true);
    p.scroll_grid_into_view(4, 2);
    p.move_to(2);
    p.move_rows(-1);
    assert_eq!(p.cursor, 2, "already on the first row");
    p.move_rows(1);
    assert_eq!(p.cursor, 6);
    p.move_rows(1);
    assert_eq!(p.cursor, 9, "the last row is shorter");
    p.move_to(1);
    p.move_rows(5);
    assert_eq!(p.cursor, 9, "column 1 of the last row");
}

#[test]
fn visual_unset_takes_marks_off_the_range() {
    let dir = tempfile::tempdir().unwrap();
    for n in ["a", "b", "c", "d"] {
        std::fs::write(dir.path().join(n), "").unwrap();
    }
    let mut p = panel_in(dir.path());
    p.mark_all();
    p.toggle_visual(true);
    p.move_by(2);
    assert_eq!(p.marked.len(), 1);
    p.move_by(-1);
    assert_eq!(p.marked.len(), 2, "c is marked again");
}

#[test]
fn searching_moves_between_matches_and_hides_nothing() {
    let dir = tempfile::tempdir().unwrap();
    for n in ["a.txt", "b.md", "c.txt", "d.md"] {
        std::fs::write(dir.path().join(n), "").unwrap();
    }
    let mut p = panel_in(dir.path());
    p.move_to(1);
    p.set_search(".txt", 1).unwrap();
    assert_eq!((p.cursor, p.len()), (2, 4), "the first match from where the search began");
    assert_eq!(p.search_positions(2), [1, 2, 3, 4]);
    assert_eq!(p.next_match(true), Some((1, 2)));
    assert_eq!(p.cursor, 0, "wraps around");
    assert_eq!(p.next_match(false), Some((2, 2)));
    p.set_search("nothing", 1).unwrap();
    assert_eq!(p.cursor, 1, "without a match the cursor goes back");
    assert_eq!(p.next_match(true), None);
    assert!(p.set_search("re:(", 1).is_err());
}

#[test]
fn marked_sizes_count_nested_items_once() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir(dir.path().join("sub")).unwrap();
    std::fs::write(dir.path().join("sub/x"), "12345").unwrap();
    std::fs::write(dir.path().join("y"), "123").unwrap();
    let mut p = panel_in(dir.path());
    p.set_tree(true);
    assert!(p.toggle_expand());
    p.mark_all();
    assert_eq!(p.marked_size(|_| None), (3, true), "sub is not measured");
    assert_eq!(p.marked_size(|_| Some(5)), (8, false));
}
