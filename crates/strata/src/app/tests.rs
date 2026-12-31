use super::input::overlay::{InputPurpose, InputState};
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
    app.open_hit(&root, &browse::grep::GrepHit { path: "hit.txt".into(), line: 1, text: String::new() });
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

fn type_name(app: &mut App, name: &str) {
    match &mut app.overlay {
        Some(Overlay::Input(input)) => input.set(name.into()),
        _ => panic!("no prompt is open"),
    }
    app.submit_input();
}

#[test]
fn new_items_are_shown_despite_a_filter() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("one"), "").unwrap();
    let mut app = test_app(&[dir.path()]);
    app.panel_mut().set_filter("one");
    app.dispatch(Action::NewFile);
    type_name(&mut app, "zebra");
    assert_eq!((hovered(&app).as_str(), app.panel().filter.as_str()), ("zebra", ""));

    app.dispatch(Action::NewFile);
    type_name(&mut app, ".env");
    assert!(dir.path().join(".env").exists());
    assert!(last_message(&app).contains("hidden file"), "{}", last_message(&app));

    app.panel_mut().set_filter("zebra");
    app.reveal(dir.path().join("one"));
    assert_eq!(hovered(&app), "one");
}

// Windows drops spaces at the end of names.
#[cfg(not(windows))]
#[test]
fn renaming_keeps_spaces_and_changes_case_only() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("notes "), "x").unwrap();
    let mut app = test_app(&[dir.path()]);
    app.dispatch(Action::Rename);
    app.submit_input();
    assert!(dir.path().join("notes ").exists(), "enter without typing renames nothing");

    app.dispatch(Action::Rename);
    type_name(&mut app, "NOTES ");
    assert_eq!(hovered(&app), "NOTES ", "{}", last_message(&app));

    std::fs::write(dir.path().join("notes 2"), "y").unwrap();
    app.panel_mut().reload();
    app.dispatch(Action::Rename);
    type_name(&mut app, "notes 2");
    assert!(last_message(&app).contains("already exists"));
    assert_eq!(std::fs::read(dir.path().join("notes 2")).unwrap(), b"y");
}

#[test]
fn going_to_an_item_by_name() {
    let dir = tempfile::tempdir().unwrap();
    for name in ["alpha", "beta", "gamma", "beta2"] {
        std::fs::write(dir.path().join(name), "").unwrap();
    }
    let mut app = test_app(&[dir.path()]);
    app.dispatch(Action::FindItem);
    app.on_paste("bet");
    assert_eq!((hovered(&app).as_str(), app.panel().len()), ("beta", 4));
    app.submit_input();
    app.dispatch(Action::FindNext);
    assert_eq!(hovered(&app), "beta2");
    assert_eq!(last_message(&app), "match 2 of 2");
    app.dispatch(Action::Clear);
    assert!(!app.panel().is_searching());

    app.panel_mut().move_to(0);
    app.dispatch(Action::FindItem);
    app.on_paste("gam");
    assert_eq!(hovered(&app), "gamma");
    app.on_key(ratatui::crossterm::event::KeyCode::Esc.into());
    assert_eq!(hovered(&app), "alpha", "esc goes back");
}

#[test]
fn tabs_move_and_stay_current() {
    let (one, two) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let mut app = test_app(&[one.path()]);
    let first = app.panel().cwd.clone();
    app.dispatch(Action::NewTab);
    app.cd(std::fs::canonicalize(two.path()).unwrap());
    let second = app.panel().cwd.clone();
    app.dispatch(Action::MoveTabRight);
    assert_eq!(app.tab, 1, "already the last");
    app.dispatch(Action::MoveTabLeft);
    assert_eq!((app.tab, &app.panel().cwd), (0, &second));
    app.dispatch(Action::NextTab);
    assert_eq!((app.tab, &app.panel().cwd), (1, &first));
}

#[test]
fn git_changes_are_listed_in_the_panel() {
    let dir = tempfile::tempdir().unwrap();
    let root = std::fs::canonicalize(dir.path()).unwrap();
    let git = std::process::Command::new("git").arg("-C").arg(&root).args(["init", "-q"]).status();
    if !git.is_ok_and(|s| s.success()) {
        return;
    }
    std::fs::create_dir(root.join("sub")).unwrap();
    std::fs::write(root.join("sub/new.txt"), "").unwrap();
    let mut app = test_app(&[&root]);
    app.dispatch(Action::GitChanges);
    let started = Instant::now();
    while app.panel().flat.is_none() || app.panel().loading {
        assert!(started.elapsed() < Duration::from_secs(20), "never listed: {}", last_message(&app));
        app.drain_events();
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!((app.panel().len(), hovered(&app).as_str()), (1, "new.txt"));
}
