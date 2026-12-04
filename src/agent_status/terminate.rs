//! Ends the process that holds a session open in another terminal (`Ⓞ`), so
//! s7s can resume it as the only writer.
//!
//! Observed on Claude Code 2.1.336 and agy 1.5.24 (macOS): on SIGTERM both exit
//! within ~3 s, print their resume hint, restore the terminal's line settings,
//! release the holder (registry entry / presence lock), and stay resumable. A
//! turn in progress is cut short: Claude keeps the prompt but not the partial
//! reply, agy keeps both. SIGKILL is never sent; it would skip that cleanup.

use super::{agents_json, Profile};
use crate::model::Agent;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// How long the holder gets to exit after SIGTERM.
const EXIT_TIMEOUT: Duration = Duration::from_secs(5);

/// Sends SIGTERM to every process holding `session_id` open in another
/// terminal and waits until they have exited. Holders are looked up now, right
/// before the signal, so a pid from an older sweep is never signalled. `Ok`
/// also when nothing holds the session any more.
pub fn terminate_open_holder(profile: &Profile, session_id: &str) -> Result<(), String> {
    let id = session_id.to_ascii_lowercase();
    let pids = match profile.agent {
        Agent::Claude => agents_json(profile).map(|json| interactive_pids(&json, &id)),
        Agent::Antigravity => {
            lock_holders(&profile.path.join("presence").join(format!("{id}.lock")))
        }
        Agent::Codex => Some(Vec::new()),
    }
    .ok_or("could not look up the process holding this session")?;
    for &pid in &pids {
        // SAFETY: kill(2) with a pid from a live lookup and a constant signal.
        if unsafe { libc::kill(pid, libc::SIGTERM) } == -1 && !gone(pid) {
            return Err(format!(
                "could not signal process {pid}: {}",
                std::io::Error::last_os_error()
            ));
        }
    }
    let started = Instant::now();
    while !pids.iter().all(|&pid| gone(pid)) {
        if started.elapsed() >= EXIT_TIMEOUT {
            return Err(format!(
                "process {} did not exit within {} s",
                pids.iter()
                    .map(i32::to_string)
                    .collect::<Vec<_>>()
                    .join(", "),
                EXIT_TIMEOUT.as_secs()
            ));
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    Ok(())
}

/// Whether `pid` no longer exists.
fn gone(pid: i32) -> bool {
    // SAFETY: signal 0 only checks that the process exists.
    let missing = unsafe { libc::kill(pid, 0) } == -1;
    missing && std::io::Error::last_os_error().raw_os_error() == Some(libc::ESRCH)
}

/// Pids of interactive `claude agents --json` entries for `id`. Background
/// workers are excluded: they are stopped with `claude stop`, never signalled.
fn interactive_pids(json: &str, id: &str) -> Vec<i32> {
    let entries: Vec<serde_json::Value> = serde_json::from_str(json).unwrap_or_default();
    entries
        .iter()
        .filter(|e| e.get("kind").and_then(|v| v.as_str()) == Some("interactive"))
        .filter(|e| {
            e.get("sessionId")
                .and_then(|v| v.as_str())
                .is_some_and(|s| s.eq_ignore_ascii_case(id))
        })
        .filter_map(|e| e.get("pid")?.as_i64()?.try_into().ok())
        .collect()
}

/// Pids with `lock` open, from `lsof -t`. macOS `F_GETLK` reports a flock as
/// held but returns pid -1, so the holder has to be found by open file. s7s
/// itself is excluded. `None` when lsof cannot run.
fn lock_holders(lock: &std::path::Path) -> Option<Vec<i32>> {
    let out = Command::new("lsof")
        .arg("-t")
        .arg(lock)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    // lsof exits 1 with no output when no process has the file open.
    if !out.status.success() && !out.stdout.is_empty() {
        return None;
    }
    let own = std::process::id() as i32;
    Some(
        String::from_utf8_lossy(&out.stdout)
            .lines()
            .filter_map(|l| l.trim().parse().ok())
            .filter(|&pid| pid != own)
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn claude_pids_come_only_from_interactive_entries_of_the_session() {
        let json = r#"[
          {"kind":"interactive","sessionId":"AA-1","pid":101},
          {"kind":"interactive","sessionId":"aa-1","pid":102},
          {"kind":"background","sessionId":"aa-1","id":"aa","pid":103},
          {"kind":"interactive","sessionId":"bb-2","pid":104},
          {"kind":"interactive","sessionId":"aa-1"}
        ]"#;
        assert_eq!(interactive_pids(json, "aa-1"), vec![101, 102]);
        assert!(interactive_pids("not json", "aa-1").is_empty());
    }

    #[test]
    fn agy_holder_of_the_presence_lock_is_terminated() {
        use std::io::BufRead;
        let root = crate::ui::test_support::TempBookmarkStore::new();
        let presence = root.path.with_file_name("presence");
        std::fs::create_dir_all(&presence).unwrap();
        let lock = presence.join("cccc-open.lock");
        std::fs::write(&lock, "").unwrap();
        let profile = Profile {
            id: "agy".into(),
            agent: Agent::Antigravity,
            name: "agy".into(),
            path: presence.parent().unwrap().to_path_buf(),
            oauth_token: None,
            active: true,
            shortcut: None,
            builtin: false,
        };
        if Command::new("lsof").arg("-v").output().is_err() {
            return; // lsof is unavailable.
        }
        assert_eq!(terminate_open_holder(&profile, "CCCC-open"), Ok(()));

        let Ok(mut child) = Command::new("perl")
            .args([
                "-e",
                "use Fcntl ':flock'; open(my $f, '<', $ARGV[0]) or die; \
                 flock($f, LOCK_EX) or die; $| = 1; print \"L\\n\"; sleep 30",
            ])
            .arg(&lock)
            .stdout(Stdio::piped())
            .spawn()
        else {
            return; // perl is unavailable.
        };
        let mut line = String::new();
        std::io::BufReader::new(child.stdout.take().unwrap())
            .read_line(&mut line)
            .unwrap();
        // An unreaped child stays a zombie that kill(pid, 0) still finds, so a
        // thread reaps it while the holder is terminated.
        let pid = child.id() as i32;
        let reaper = std::thread::spawn(move || child.wait());
        assert_eq!(terminate_open_holder(&profile, "CCCC-open"), Ok(()));
        assert!(!reaper.join().unwrap().unwrap().success());
        assert!(gone(pid));
    }
}
