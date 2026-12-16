use super::*;
use crate::model::Agent;
use crate::usage::{Attempt, ResetCountdown, Success, UsageSnapshot};
use clap::Parser;
use std::path::PathBuf;

fn profile(id: &str, agent: Agent, active: bool) -> Profile {
    Profile {
        id: id.to_string(),
        agent,
        name: id.to_string(),
        path: PathBuf::from(format!("/tmp/{id}")),
        oauth_token: None,
        active,
        shortcut: None,
        builtin: false,
    }
}

fn store() -> ProfileStore {
    ProfileStore {
        profiles: vec![
            profile("claude-a", Agent::Claude, true),
            profile("claude-b", Agent::Claude, false),
            profile("codex-a", Agent::Codex, true),
        ],
    }
}

#[derive(Parser)]
struct Wrapper {
    #[command(flatten)]
    args: UsageArgs,
}

fn args(argv: &[&str]) -> UsageArgs {
    Wrapper::parse_from(std::iter::once("s7s").chain(argv.iter().copied())).args
}

fn ids(picked: Result<Vec<Profile>, String>) -> Vec<String> {
    picked.unwrap().into_iter().map(|p| p.id).collect()
}

#[test]
fn selection_defaults_to_active_profiles() {
    assert_eq!(ids(select(&store(), &args(&[]))), ["claude-a", "codex-a"]);
    assert_eq!(
        ids(select(&store(), &args(&["--all"]))),
        ["claude-a", "claude-b", "codex-a"]
    );
}

#[test]
fn agent_and_profile_filters_combine() {
    assert_eq!(
        ids(select(&store(), &args(&["--agent", "codex"]))),
        ["codex-a"]
    );
    // An explicit profile is selected even when inactive.
    assert_eq!(
        ids(select(&store(), &args(&["--profile", "claude-b"]))),
        ["claude-b"]
    );
    assert!(select(
        &store(),
        &args(&["--profile", "claude-b", "--agent", "codex"])
    )
    .is_err());
    assert!(select(&store(), &args(&["--profile", "nope"])).is_err());
}

#[test]
fn cached_conflicts_with_force() {
    assert!(Wrapper::try_parse_from(["s7s", "--cached", "--force"]).is_err());
}

fn ready_row(at_ms: i64) -> Row {
    let reset = |hours| {
        Some(ResetCountdown {
            days: 0,
            hours,
            minutes: 0,
        })
    };
    let snapshot = UsageSnapshot {
        current: Some(UsageWindow {
            pct_left: 72,
            reset: reset(2),
        }),
        weekly: None,
    };
    let p = profile("claude-a", Agent::Claude, true);
    Row {
        entry: Some(SharedEntry {
            path: p.path.clone(),
            success: Some(Success { at_ms, snapshot }),
            attempt: Some(Attempt {
                at_ms,
                outcome: Outcome::Ready,
            }),
        }),
        profile: p,
        origin: Some(Origin::Probed),
        error: None,
    }
}

#[test]
fn json_reports_absolute_reset_times() {
    let at = 1_000_000;
    let v = to_json(&[ready_row(at)], at + 60_000);
    let p = &v["profiles"][0];
    assert_eq!(p["status"], "ready");
    assert_eq!(p["source"], "probed");
    assert_eq!(p["five_hour"]["pct_left"], 72);
    assert_eq!(p["five_hour"]["resets_at_ms"], at + 2 * 3_600_000);
    assert_eq!(p["five_hour"]["reset_passed"], false);
    assert!(p["weekly"].is_null());

    let late = to_json(&[ready_row(at)], at + 3 * 3_600_000);
    assert_eq!(late["profiles"][0]["five_hour"]["reset_passed"], true);
}

#[test]
fn table_shows_values_and_missing_windows() {
    let at = 1_000_000;
    let mut never = ready_row(at);
    never.entry = None;
    never.profile.name = "never".into();
    let table = to_table(&[ready_row(at), never], at);
    let lines: Vec<&str> = table.lines().collect();
    assert!(lines[0].starts_with("PROFILE"));
    assert!(lines[1].contains(" 72%(2h  0m)"), "{}", lines[1]);
    assert!(lines[1].contains("just now") && lines[1].ends_with("ready"));
    assert!(lines[2].ends_with("never_queried"));
    assert!(lines[2].contains("--%"));
}

#[test]
fn only_failures_logouts_and_missing_folders_fail_the_exit_code() {
    assert!(is_problem(Some(Outcome::Failed)));
    assert!(is_problem(Some(Outcome::NotLoggedIn)));
    assert!(is_problem(Some(Outcome::MissingDir)));
    assert!(!is_problem(Some(Outcome::NotInstalled)));
    assert!(!is_problem(Some(Outcome::Unavailable)));
    assert!(!is_problem(None));
}
