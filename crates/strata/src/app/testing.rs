//! Helpers for tests that drive a whole [`App`].

use super::*;

/// An app with a panel for each of `dirs`, for tests.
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
