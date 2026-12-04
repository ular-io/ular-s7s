//! Antigravity live status: a running agy holds an exclusive `flock` on
//! `presence/<conversation id>.lock` and releases it on exit.

use super::{LiveEntry, LiveStatus, StatusMap};
use std::path::Path;

/// Reports every agy conversation whose presence lock another process holds.
/// A missing presence folder means no conversation has run there yet.
pub(super) fn query(presence: &Path) -> Option<StatusMap> {
    let entries = match std::fs::read_dir(presence) {
        Ok(entries) => entries,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Some(StatusMap::new()),
        Err(_) => return None,
    };
    let mut map = StatusMap::new();
    for path in entries.flatten().map(|e| e.path()) {
        if path.extension().and_then(|e| e.to_str()) != Some("lock") {
            continue;
        }
        let Some(id) = path.file_stem().and_then(|s| s.to_str()) else {
            continue;
        };
        if lock_held(&path) == Some(true) {
            map.insert(
                id.to_ascii_lowercase(),
                LiveEntry {
                    status: LiveStatus::Open,
                    job: None,
                },
            );
        }
    }
    Some(map)
}

/// Whether another process holds a `flock` on `path`. `None` when it cannot
/// be checked.
#[cfg(target_os = "macos")]
fn lock_held(path: &Path) -> Option<bool> {
    use std::os::fd::AsRawFd;
    let file = std::fs::File::open(path).ok()?;
    // macOS reports flock locks through F_GETLK, which acquires nothing, so the
    // check can never collide with agy taking the lock at the same moment.
    let mut probe: libc::flock = unsafe { std::mem::zeroed() };
    probe.l_type = libc::F_WRLCK as _;
    probe.l_whence = libc::SEEK_SET as _;
    if unsafe { libc::fcntl(file.as_raw_fd(), libc::F_GETLK, &mut probe) } == -1 {
        return None;
    }
    Some(i32::from(probe.l_type) != libc::F_UNLCK as i32)
}

/// Whether another process holds a `flock` on `path`. `None` when it cannot
/// be checked.
#[cfg(not(target_os = "macos"))]
fn lock_held(path: &Path) -> Option<bool> {
    use std::os::fd::AsRawFd;
    let file = std::fs::File::open(path).ok()?;
    // Linux keeps flock and fcntl locks apart, so probe with a non-blocking
    // shared flock and release it at once.
    let fd = file.as_raw_fd();
    if unsafe { libc::flock(fd, libc::LOCK_SH | libc::LOCK_NB) } == 0 {
        unsafe { libc::flock(fd, libc::LOCK_UN) };
        return Some(false);
    }
    match std::io::Error::last_os_error().raw_os_error() {
        Some(libc::EWOULDBLOCK) => Some(true),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn agy_presence_reports_only_conversations_another_process_locks() {
        use std::io::BufRead;
        let root = crate::ui::test_support::TempBookmarkStore::new();
        let presence = root.path.with_file_name("presence");
        assert!(query(&presence).unwrap().is_empty(), "no folder yet");

        std::fs::create_dir_all(&presence).unwrap();
        let open = presence.join("AAAA-open.lock");
        std::fs::write(&open, "").unwrap();
        std::fs::write(presence.join("bbbb-closed.lock"), "").unwrap();
        std::fs::write(presence.join("notes.txt"), "").unwrap();
        assert!(query(&presence).unwrap().is_empty(), "nothing locked");

        // Another process takes the exclusive flock agy holds while open.
        let Ok(mut child) = std::process::Command::new("perl")
            .args([
                "-e",
                "use Fcntl ':flock'; open(my $f, '<', $ARGV[0]) or die; \
                 flock($f, LOCK_EX) or die; $| = 1; print \"L\\n\"; sleep 30",
            ])
            .arg(&open)
            .stdout(std::process::Stdio::piped())
            .spawn()
        else {
            return; // perl is unavailable; the unlocked cases above still ran.
        };
        let mut line = String::new();
        std::io::BufReader::new(child.stdout.take().unwrap())
            .read_line(&mut line)
            .unwrap();
        let map = query(&presence).unwrap();
        let _ = child.kill();
        let _ = child.wait();
        assert_eq!(line.trim(), "L");
        assert_eq!(map.len(), 1, "{map:?}");
        assert_eq!(map["aaaa-open"].status, LiveStatus::Open);
        assert_eq!(map["aaaa-open"].job, None);
    }
}
