//! Background workers. Each sends its result to the UI as an [`AppEvent`].

use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::mpsc::Sender;
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant, SystemTime};

use strata_core::inspect::HashAlgo;
use strata_core::nas::{self, Connection};
use strata_core::ssh::SshConfig;
use strata_sys::docker::{self, ContainerAction};
use strata_sys::{IoSampler, MemoryMonitor};

use crate::event::{AppEvent, Metrics, NasStatus};

/// Samples disks, I/O and memory forever at `interval`.
pub fn spawn_metrics(tx: Sender<AppEvent>, interval: Duration) {
    thread::spawn(move || {
        let mut io = IoSampler::new();
        let mut memory = MemoryMonitor::new();
        let mut disks = strata_sys::list_disks();
        let mut disks_at = Instant::now();
        io.sample();
        loop {
            thread::sleep(interval);
            if disks_at.elapsed() > Duration::from_secs(5) {
                disks = strata_sys::list_disks();
                disks_at = Instant::now();
            }
            let metrics = Metrics { disks: disks.clone(), io: io.sample(), memory: memory.sample() };
            if tx.send(AppEvent::Metrics(Box::new(metrics))).is_err() {
                return;
            }
        }
    });
}

pub fn list_containers(tx: Sender<AppEvent>) {
    thread::spawn(move || {
        let result = docker::list_containers().map_err(|e| format!("{e:#}"));
        let _ = tx.send(AppEvent::Docker(result));
    });
}

pub fn container_action(tx: Sender<AppEvent>, id: String, name: String, action: ContainerAction) {
    thread::spawn(move || {
        let event = match docker::act(&id, action) {
            Ok(()) => {
                AppEvent::Notify { message: format!("{} {name}", action.verb()), level: strata_plugin::Level::Info }
            }
            Err(e) => AppEvent::Notify {
                message: format!("docker {}: {e:#}", action.verb()),
                level: strata_plugin::Level::Error,
            },
        };
        let _ = tx.send(event);
        let _ = tx.send(AppEvent::DockerChanged);
    });
}

pub fn container_logs(tx: Sender<AppEvent>, id: String, name: String) {
    thread::spawn(move || {
        let body = docker::logs(&id, 500).unwrap_or_else(|e| format!("{e:#}"));
        let _ = tx.send(AppEvent::Text { title: format!("logs: {name}"), body });
    });
}

pub fn probe_connections(tx: Sender<AppEvent>, connections: Vec<Connection>) {
    if connections.is_empty() {
        return;
    }
    thread::spawn(move || {
        let ssh = SshConfig::load();
        let statuses = thread::scope(|s| {
            let handles: Vec<_> = connections
                .iter()
                .map(|c| {
                    let target = ssh.apply(c);
                    s.spawn(move || NasStatus {
                        name: c.name.clone(),
                        reach: match (target, nas::probe_ports(c)) {
                            (Err(_), _) => nas::Reachability::Down("needs a jump host (unsupported)".into()),
                            (Ok(_), ports) if ports.is_empty() => nas::Reachability::Unknown,
                            (Ok(target), _) => {
                                nas::probe(&target.host, &nas::probe_ports(&target), Duration::from_secs(2))
                            }
                        },
                        mounted: c.mounted_at(),
                        checked: SystemTime::now(),
                    })
                })
                .collect();
            handles.into_iter().filter_map(|h| h.join().ok()).collect()
        });
        let _ = tx.send(AppEvent::Nas(statuses));
    });
}

pub fn diagnose(tx: Sender<AppEvent>, conn: Connection) {
    thread::spawn(move || {
        let steps = nas::diagnose(&conn);
        let _ = tx.send(AppEvent::Diagnosed { name: conn.name, steps });
    });
}

/// Connects over SFTP, with what `~/.ssh/config` says about the host.
/// `accepted` is a host key fingerprint the user has just approved.
#[cfg(feature = "sftp")]
pub fn connect_sftp(tx: Sender<AppEvent>, conn: Connection, password: Option<String>, accepted: Option<String>) {
    use strata_core::ssh::HostKeyError;
    use strata_core::vfs::{SftpAuth, SftpVfs};
    thread::spawn(move || {
        let target = match SshConfig::load().apply(&conn) {
            Ok(target) => target,
            Err(e) => {
                let result = Err(format!("{e:#}"));
                let _ = tx.send(AppEvent::Connected { conn, result, path: PathBuf::new() });
                return;
            }
        };
        let user = target.user.clone().unwrap_or_else(|| std::env::var("USER").unwrap_or_else(|_| "root".into()));
        let auth = match (&password, &target.identity_file) {
            (Some(pw), _) => SftpAuth::Password(pw.clone()),
            (None, Some(key)) => SftpAuth::Key(strata_core::util::expand_tilde(&key.to_string_lossy())),
            (None, None) => SftpAuth::Auto,
        };
        let connect = |auth: &SftpAuth| SftpVfs::connect(&target.host, target.port(), &user, auth, accepted.as_deref());
        let mut result = connect(&auth);
        if let Some(problem) = result.as_ref().err().and_then(|e| e.downcast_ref::<HostKeyError>()) {
            let _ = tx.send(AppEvent::HostKey { conn, password, problem: Box::new(problem.clone()) });
            return;
        }
        // Keys and agent failed: try the password saved in the keychain.
        if result.is_err() && !matches!(auth, SftpAuth::Password(_)) {
            if let Some(saved) = strata_core::secrets::get(&conn.name) {
                result = connect(&SftpAuth::Password(saved));
            }
        }
        let result = result.map(|v| Arc::new(v) as strata_core::VfsRef).map_err(|e| format!("{e:#}"));
        let path = match (&result, conn.share.is_empty()) {
            (Ok(vfs), true) => vfs.home(),
            _ => PathBuf::from(&conn.share),
        };
        let _ = tx.send(AppEvent::Connected { conn, result, path });
    });
}

/// Opens an S3, WebDAV, FTP or rclone connection: builds the rclone remote,
/// with the given or saved password, and lists the start folder to check it.
pub fn connect_rclone(tx: Sender<AppEvent>, conn: Connection, password: Option<String>) {
    use strata_core::vfs::RcloneVfs;
    use strata_core::Vfs;
    thread::spawn(move || {
        let password = password.or_else(|| strata_core::secrets::get(&conn.name));
        let result = conn.rclone_remote(password.as_deref()).and_then(|r| {
            let vfs = RcloneVfs::new(conn.protocol.as_str(), conn.name.clone(), r.remote, r.env, r.home);
            vfs.read_dir(&vfs.home())?;
            Ok(Arc::new(vfs) as strata_core::VfsRef)
        });
        let result = result.map_err(|e| {
            let e = format!("{e:#}");
            // rclone reports refused logins in the server's own words.
            let lower = e.to_ascii_lowercase();
            let denied = [
                "401",
                "403",
                "530 ",
                "unauthorized",
                "login incorrect",
                "accessdenied",
                "signaturedoesnotmatch",
                "invalidaccesskeyid",
            ];
            if lower.contains("get credentials") || lower.contains("no valid providers") {
                "no AWS credentials: set AWS_ACCESS_KEY_ID and AWS_SECRET_ACCESS_KEY or an AWS profile, \
                 or put the access key in the URL (s3+https://KEY@host/bucket)"
                    .to_string()
            } else if denied.iter().any(|d| lower.contains(d)) {
                format!("authentication failed: {e}")
            } else {
                e
            }
        });
        let path = result.as_ref().map(|v| v.home()).unwrap_or_default();
        let _ = tx.send(AppEvent::Connected { conn, result, path });
    });
}

pub fn disk_usage(tx: Sender<AppEvent>, root: PathBuf, cancel: Arc<AtomicBool>) {
    thread::spawn(move || {
        if let Some(report) = strata_sys::du::scan(&root, &cancel) {
            let _ = tx.send(AppEvent::DiskUsage(report));
        }
    });
}

/// Reads the hovered file's header and, when asked, its checksums.
pub fn inspect(
    tx: Sender<AppEvent>,
    vfs: strata_core::VfsRef,
    path: PathBuf,
    algos: Vec<HashAlgo>,
    progress: Arc<strata_core::jobs::Progress>,
) {
    thread::spawn(move || {
        // A link to a pipe or device: opening it could wait forever.
        if vfs.local_path(&path).and_then(|p| std::fs::metadata(p).ok()).is_some_and(|m| !m.is_file()) {
            return;
        }
        let arch = strata_core::inspect::file_arch(&*vfs, &path);
        let _ = tx.send(AppEvent::Inspected { path: path.clone(), arch });
        if algos.is_empty() {
            return;
        }
        match strata_core::inspect::hash_file(&*vfs, &path, &algos, &progress) {
            Err(e) if e.is::<strata_core::jobs::Cancelled>() => {}
            result => {
                let sums = result.map(|sums| algos.into_iter().zip(sums).collect()).map_err(|e| format!("{e:#}"));
                let _ = tx.send(AppEvent::Checksum { path, sums });
            }
        }
    });
}

pub fn find_files(tx: Sender<AppEvent>, root: PathBuf, show_hidden: bool, cancel: Arc<AtomicBool>) {
    thread::spawn(move || {
        let files = strata_core::search::walk_files(&root, 100_000, show_hidden, &cancel);
        let _ = tx.send(AppEvent::Found { root, files });
    });
}

/// Asks GitHub for the latest release, at most once a day, and reports it
/// when it is newer than this build. Stays quiet on any failure.
pub fn check_for_update(tx: Sender<AppEvent>) {
    let stamp = strata_config::data_dir().join("last-update-check");
    let checked_recently = std::fs::metadata(&stamp)
        .and_then(|m| m.modified())
        .is_ok_and(|t| t.elapsed().is_ok_and(|age| age < Duration::from_secs(24 * 60 * 60)));
    if checked_recently {
        return;
    }
    thread::spawn(move || {
        let api = env!("CARGO_PKG_REPOSITORY").replace("https://github.com/", "https://api.github.com/repos/");
        let Ok(out) = std::process::Command::new("curl")
            .args(["-fsSL", "--max-time", "10", "-H", "Accept: application/vnd.github+json"])
            .arg(format!("{api}/releases/latest"))
            .stdin(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .output()
        else {
            return;
        };
        if !out.status.success() {
            return;
        }
        let _ = std::fs::create_dir_all(stamp.parent().unwrap_or(&stamp));
        let _ = std::fs::write(&stamp, b"");
        let Some(tag) = serde_json::from_slice::<serde_json::Value>(&out.stdout)
            .ok()
            .and_then(|v| v["tag_name"].as_str().map(str::to_string))
        else {
            return;
        };
        let current = env!("CARGO_PKG_VERSION");
        if is_newer(&tag, current) {
            let message = format!("strata {tag} is available (you have {current})");
            let _ = tx.send(AppEvent::Notify { message, level: strata_plugin::Level::Warn });
        }
    });
}

/// Whether version `latest` (`v1.2.3` or `1.2.3`) is above `current`.
fn is_newer(latest: &str, current: &str) -> bool {
    let parse = |v: &str| -> Option<Vec<u64>> {
        let core = v.trim().trim_start_matches('v').split(['-', '+']).next()?;
        core.split('.').map(|n| n.parse().ok()).collect()
    };
    match (parse(latest), parse(current)) {
        (Some(a), Some(b)) => a > b,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::is_newer;

    #[test]
    fn compares_versions() {
        assert!(is_newer("v0.2.0", "0.1.0"));
        assert!(is_newer("0.10.0", "0.9.9"));
        assert!(!is_newer("v0.1.0", "0.1.0"));
        assert!(!is_newer("v0.1.0-rc1", "0.1.0"));
        assert!(!is_newer("nightly", "0.1.0"));
    }
}
