use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

static SI_UNITS: AtomicBool = AtomicBool::new(false);

/// Makes [`human_size`] use powers of 1000 (`kB`, `MB`) instead of 1024.
pub fn set_si_units(si: bool) {
    SI_UNITS.store(si, Ordering::Relaxed);
}

/// Formats a byte count, e.g. `1.5 GiB` (or `1.6 GB` after [`set_si_units`]).
pub fn human_size(bytes: u64) -> String {
    if SI_UNITS.load(Ordering::Relaxed) {
        format_size(bytes, 1000.0, &["B", "kB", "MB", "GB", "TB", "PB"])
    } else {
        format_size(bytes, 1024.0, &["B", "KiB", "MiB", "GiB", "TiB", "PiB"])
    }
}

fn format_size(bytes: u64, base: f64, units: &[&str]) -> String {
    if (bytes as f64) < base {
        return format!("{bytes} B");
    }
    let mut value = bytes as f64;
    let mut unit = 0;
    // What would round up to a full unit moves on: 1.0 MiB, not 1024.0 KiB.
    while value >= base - 0.05 && unit < units.len() - 1 {
        value /= base;
        unit += 1;
    }
    format!("{value:.1} {}", units[unit])
}

/// Renders unix permission bits as `rwxr-xr-x`.
pub fn permissions_string(mode: u32) -> String {
    let mut out = String::with_capacity(9);
    for shift in [6, 3, 0] {
        let bits = (mode >> shift) & 0o7;
        out.push(if bits & 4 != 0 { 'r' } else { '-' });
        out.push(if bits & 2 != 0 { 'w' } else { '-' });
        out.push(if bits & 1 != 0 { 'x' } else { '-' });
    }
    out
}

/// Minimal glob: `*` matches any run, `?` one character; case-insensitive.
pub fn glob_match(pattern: &str, name: &str) -> bool {
    let p: Vec<char> = pattern.chars().collect();
    let n: Vec<char> = name.chars().collect();
    let (mut i, mut j) = (0, 0);
    // After the last `*`: where the pattern goes on, and in the name too.
    // Only that star is retried, as trying all of them takes exponential time.
    let mut star: Option<(usize, usize)> = None;
    while j < n.len() {
        match p.get(i) {
            Some('*') => {
                i += 1;
                star = Some((i, j));
            }
            Some(c) if *c == '?' || c.eq_ignore_ascii_case(&n[j]) => {
                i += 1;
                j += 1;
            }
            _ => {
                let Some((after, from)) = star else { return false };
                star = Some((after, from + 1));
                (i, j) = (after, from + 1);
            }
        }
    }
    p[i..].iter().all(|c| *c == '*')
}

/// Converts a path to a forward-slash string, as remote backends expect.
/// Elsewhere than on Windows a backslash is part of a name and stays.
pub fn posix(path: &Path) -> String {
    let s = path.to_string_lossy();
    let s = if cfg!(windows) { s.replace('\\', "/") } else { s.into_owned() };
    if s.is_empty() {
        "/".to_string()
    } else {
        s
    }
}

/// Joins a remote (POSIX) path without relying on the host separator.
pub fn posix_join(base: &Path, name: &str) -> PathBuf {
    let base = posix(base);
    if base.ends_with('/') {
        PathBuf::from(format!("{base}{name}"))
    } else {
        PathBuf::from(format!("{base}/{name}"))
    }
}

/// Expands a leading `~` to the home directory.
pub fn expand_tilde(input: &str) -> PathBuf {
    // `~` or `~/…` only: `~bob/x` is someone else's home, not `$HOME/bob/x`.
    if let Some(rest) = input.strip_prefix('~').filter(|r| r.is_empty() || r.starts_with(['/', '\\'])) {
        if let Some(home) = dirs::home_dir() {
            return home.join(rest.trim_start_matches(['/', '\\']));
        }
    }
    PathBuf::from(input)
}

/// Returns a name that does not collide with `exists`, e.g. `file (1).txt`.
pub fn unique_name(name: &str, exists: impl Fn(&str) -> bool) -> String {
    if !exists(name) {
        return name.to_string();
    }
    let (stem, ext) = match name.rsplit_once('.') {
        Some((stem, ext)) if !stem.is_empty() => (stem, format!(".{ext}")),
        _ => (name, String::new()),
    };
    (1..)
        .map(|n| format!("{stem} ({n}){ext}"))
        .find(|candidate| !exists(candidate))
        .expect("an unused name always exists")
}

const BASE64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// Standard base64 (RFC 4648) with `=` padding.
pub fn base64(input: &[u8]) -> String {
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b = [chunk[0], *chunk.get(1).unwrap_or(&0), *chunk.get(2).unwrap_or(&0)];
        let n = (b[0] as u32) << 16 | (b[1] as u32) << 8 | b[2] as u32;
        for i in 0..4 {
            if i <= chunk.len() {
                out.push(BASE64[(n >> (18 - 6 * i) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

/// Decodes standard base64, with or without padding. `None` on any other
/// character.
pub fn base64_decode(input: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(input.len() / 4 * 3);
    let (mut acc, mut bits) = (0u32, 0);
    for c in input.trim_end_matches('=').bytes() {
        let v = BASE64.iter().position(|&b| b == c)? as u32;
        acc = acc << 6 | v;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
        }
    }
    Some(out)
}

/// Splits a command line into arguments, honouring single quotes, double
/// quotes and backslash escapes: `code --wait "my dir"` → 3 arguments.
pub fn split_command(line: &str) -> Vec<String> {
    let mut args = Vec::new();
    let mut current = String::new();
    let mut in_arg = false;
    let mut chars = line.chars();
    let mut quote: Option<char> = None;
    while let Some(c) = chars.next() {
        match (quote, c) {
            (Some(q), c) if c == q => quote = None,
            (Some('"'), '\\') | (None, '\\') => {
                if let Some(next) = chars.next() {
                    current.push(next);
                    in_arg = true;
                }
            }
            (Some(_), c) => current.push(c),
            (None, '\'' | '"') => {
                quote = Some(c);
                in_arg = true;
            }
            (None, c) if c.is_whitespace() => {
                if in_arg {
                    args.push(std::mem::take(&mut current));
                    in_arg = false;
                }
            }
            (None, c) => {
                current.push(c);
                in_arg = true;
            }
        }
    }
    if in_arg {
        args.push(current);
    }
    args
}

/// Shell-quotes a single argument for POSIX `sh`.
pub fn shell_quote(arg: &str) -> String {
    format!("'{}'", arg.replace('\'', r"'\''"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_matches_rfc4648() {
        assert_eq!(base64(b""), "");
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foobar"), "Zm9vYmFy");
        for text in ["", "f", "fo", "foo", "foobar"] {
            assert_eq!(base64_decode(&base64(text.as_bytes())).unwrap(), text.as_bytes());
        }
        assert_eq!(base64_decode("Zm8").unwrap(), b"fo", "padding is optional");
        assert_eq!(base64_decode("Zm9v!"), None);
    }

    #[test]
    fn sizes_are_human_readable() {
        assert_eq!(human_size(512), "512 B");
        assert_eq!(human_size(1536), "1.5 KiB");
        assert_eq!(human_size(1024 * 1024 - 1), "1.0 MiB", "never 1024.0 KiB");
        assert_eq!(human_size(3 * 1024 * 1024 * 1024), "3.0 GiB");
        let si = ["B", "kB", "MB", "GB", "TB", "PB"];
        assert_eq!(format_size(999, 1000.0, &si), "999 B");
        assert_eq!(format_size(1500, 1000.0, &si), "1.5 kB");
    }

    #[test]
    fn permissions_render() {
        assert_eq!(permissions_string(0o755), "rwxr-xr-x");
        assert_eq!(permissions_string(0o640), "rw-r-----");
    }

    #[test]
    fn unique_names_skip_existing() {
        let taken = ["a.txt", "a (1).txt"];
        assert_eq!(unique_name("a.txt", |n| taken.contains(&n)), "a (2).txt");
        assert_eq!(unique_name("b", |n| taken.contains(&n)), "b");
        assert_eq!(unique_name(".bashrc", |n| n == ".bashrc"), ".bashrc (1)");
    }

    #[test]
    fn splits_command_lines() {
        assert_eq!(split_command("code --wait"), ["code", "--wait"]);
        assert_eq!(split_command(r#"sh -c 'echo hi > out' "a b" c\ d"#), ["sh", "-c", "echo hi > out", "a b", "c d"]);
        assert_eq!(split_command("x ''"), ["x", ""]);
        assert!(split_command("   ").is_empty());
    }

    #[test]
    fn quoting_escapes_single_quotes() {
        assert_eq!(shell_quote("it's"), r"'it'\''s'");
    }

    #[test]
    fn an_escape_starts_an_argument() {
        assert_eq!(split_command(r"\*.log foo"), ["*.log", "foo"]);
        assert_eq!(split_command(r"\* foo"), ["*", "foo"]);
        assert_eq!(split_command(r"a \ "), ["a", " "]);
    }

    #[test]
    fn globs_with_many_stars_finish() {
        assert!(glob_match("*a*B?", "xxabc"));
        assert!(glob_match("*", "") && glob_match("a**", "a") && !glob_match("a?", "a"));
        assert!(!glob_match("*.log", "a.logs"));
        assert!(!glob_match(
            &"*a".repeat(20).replace("**", "*").chars().chain(['b']).collect::<String>(),
            &"a".repeat(200)
        ));
    }

    #[cfg(not(windows))]
    #[test]
    fn backslashes_in_unix_names_are_kept() {
        // Deleting the remote file `a\b` must not delete `b` in `a`.
        assert_eq!(posix(Path::new(r"/srv/a\b")), r"/srv/a\b");
        assert_eq!(posix_join(Path::new(r"/srv/a\b"), "c"), Path::new(r"/srv/a\b/c"));
    }
}
