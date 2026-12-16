//! `s7s usage`: refresh and print remaining usage per profile without the TUI.
//!
//! Queries go through the same shared cache and per-profile lock as the TUI
//! (`usage::spawn_fetch_shared`), so a result lands in every running TUI and a
//! profile another instance is already querying is not probed twice.
//! Exit codes: 0 when every selected profile is fine, 1 when one failed, is
//! logged out, or lost its config folder (values are still printed), and for
//! lookup errors; 2 for invalid arguments (clap).

use crate::profile::{Profile, ProfileStore};
use crate::session_context::resolve::parse_agent;
use crate::ui::render::{age_label, window_text};
use crate::usage::{self, now_ms, Origin, Outcome, SharedEntry, UsageWindow};
use clap::Args;
use serde_json::{json, Value};
use std::time::Duration;

/// Upper bound for probe children to finish exiting before the process does.
const CLEANUP_LIMIT: Duration = Duration::from_secs(10);

/// Refresh and print remaining usage (5h / weekly) per profile.
#[derive(Args, Debug)]
#[command(after_help = "\
Without --cached, each selected profile's agent CLI is queried (a value stored
under a minute ago is reused unless --force) and the result is stored where
running s7s windows pick it up. Selection defaults to active profiles; --profile
names profiles explicitly, inactive ones included.

Examples:
  s7s usage
  s7s usage --agent claude --agent codex
  s7s usage --profile builtin-codex --force
  s7s usage --cached --json")]
pub struct UsageArgs {
    /// Restrict to agent(s) (repeatable → OR)
    #[arg(long, value_parser = ["claude", "codex", "antigravity"])]
    pub agent: Vec<String>,
    /// Restrict to profile ID(s) (repeatable → OR), inactive ones included
    #[arg(long)]
    pub profile: Vec<String>,
    /// Include inactive profiles
    #[arg(long)]
    pub all: bool,
    /// Print stored values without running any agent CLI
    #[arg(long, conflicts_with = "force")]
    pub cached: bool,
    /// Run the agent CLI even when a value was stored under a minute ago
    #[arg(long)]
    pub force: bool,
    /// Print JSON instead of a table
    #[arg(long)]
    pub json: bool,
}

/// One selected profile with the entry it ended up with.
struct Row {
    profile: Profile,
    entry: Option<SharedEntry>,
    origin: Option<Origin>,
    error: Option<String>,
}

pub fn run(args: &UsageArgs) -> i32 {
    let store = ProfileStore::load();
    let targets = match select(&store, args) {
        Ok(targets) => targets,
        Err(msg) => {
            eprintln!("error: {msg}");
            eprintln!(
                "hint: known profile IDs: {}",
                crate::session_cli::known_profile_ids(&store)
            );
            return 1;
        }
    };
    let cache = crate::config::usage_cache_path();
    let rows = if args.cached {
        match usage::load_shared(&cache) {
            Ok(entries) => targets
                .into_iter()
                .map(|profile| Row {
                    entry: usage::entry_for(&entries, &profile),
                    profile,
                    origin: None,
                    error: None,
                })
                .collect(),
            Err(e) => {
                eprintln!("error: {e}");
                return 1;
            }
        }
    } else {
        query(targets, cache, !args.force)
    };
    for row in &rows {
        if let Some(reason) = &row.error {
            eprintln!("warning: {}: {reason}", row.profile.id);
        }
    }
    let now = now_ms();
    if args.json {
        println!(
            "{}",
            serde_json::to_string_pretty(&to_json(&rows, now)).unwrap_or_default()
        );
    } else {
        print!("{}", to_table(&rows, now));
    }
    if rows.iter().any(|r| is_problem(outcome(r))) {
        1
    } else {
        0
    }
}

/// Profiles the arguments select, in profile-store order.
fn select(store: &ProfileStore, args: &UsageArgs) -> Result<Vec<Profile>, String> {
    if let Some(unknown) = args.profile.iter().find(|id| store.find(id).is_none()) {
        return Err(format!("profile '{unknown}' does not exist"));
    }
    let agents: Vec<_> = args.agent.iter().filter_map(|a| parse_agent(a)).collect();
    let picked: Vec<Profile> = store
        .profiles
        .iter()
        .filter(|p| {
            if args.profile.is_empty() {
                args.all || p.active
            } else {
                args.profile.contains(&p.id)
            }
        })
        .filter(|p| agents.is_empty() || agents.contains(&p.agent))
        .cloned()
        .collect();
    if picked.is_empty() {
        return Err("no profile matches the selection".to_string());
    }
    Ok(picked)
}

/// Queries `targets` in parallel through the shared cache, then waits for the
/// probe children to exit so none outlives this process.
fn query(targets: Vec<Profile>, cache: std::path::PathBuf, reuse: bool) -> Vec<Row> {
    let rx = usage::spawn_fetch_shared(targets.clone(), cache, reuse);
    let mut rows: Vec<Row> = targets
        .into_iter()
        .map(|profile| Row {
            profile,
            entry: None,
            origin: None,
            error: None,
        })
        .collect();
    // Every worker sends exactly once; the loop ends when all senders are gone.
    for (id, fetched) in rx {
        if let Some(row) = rows.iter_mut().find(|r| r.profile.id == id) {
            row.entry = Some(fetched.entry);
            row.origin = Some(fetched.origin);
            row.error = fetched.error;
        }
    }
    crate::probe::pty::wait_for_cleanups(CLEANUP_LIMIT);
    rows
}

fn outcome(row: &Row) -> Option<Outcome> {
    row.entry.as_ref()?.attempt.map(|a| a.outcome)
}

fn is_problem(outcome: Option<Outcome>) -> bool {
    matches!(
        outcome,
        Some(Outcome::Failed | Outcome::NotLoggedIn | Outcome::MissingDir)
    )
}

fn status_label(outcome: Option<Outcome>) -> &'static str {
    match outcome {
        None => "never_queried",
        Some(Outcome::Ready) => "ready",
        Some(Outcome::Failed) => "failed",
        Some(Outcome::NotLoggedIn) => "not_logged_in",
        Some(Outcome::NotInstalled) => "not_installed",
        Some(Outcome::MissingDir) => "missing_dir",
        Some(Outcome::Unavailable) => "unavailable",
    }
}

fn origin_label(origin: Option<Origin>) -> &'static str {
    match origin {
        None => "cache",
        Some(Origin::Probed) => "probed",
        Some(Origin::Reused) => "reused",
        Some(Origin::Waited) => "other_instance",
    }
}

fn to_table(rows: &[Row], now: i64) -> String {
    let name_w = rows
        .iter()
        .map(|r| r.profile.name.chars().count())
        .chain([7])
        .max()
        .unwrap_or(7);
    let mut out = format!(
        "{:<name_w$}  {:<11}  {:<12}  {:<12}  {:<9}  STATUS\n",
        "PROFILE", "AGENT", "5H(LEFT)", "1W(LEFT)", "UPDATED"
    );
    for row in rows {
        let success = row.entry.as_ref().and_then(|e| e.success);
        let cell = |window: Option<UsageWindow>, weekly: bool| match window {
            Some(w) => window_text(w, weekly, success.map(|s| s.at_ms), now).0,
            None => "--%".to_string(),
        };
        let (current, weekly) = match success {
            Some(s) => (
                cell(s.snapshot.current, false),
                cell(s.snapshot.weekly, true),
            ),
            None => ("--%".to_string(), "--%".to_string()),
        };
        let updated = success.map_or("-".to_string(), |s| age_label(s.at_ms, now));
        out.push_str(&format!(
            "{:<name_w$}  {:<11}  {:<12}  {:<12}  {:<9}  {}\n",
            row.profile.name,
            row.profile.agent.label(),
            current,
            weekly,
            updated,
            status_label(outcome(row)),
        ));
    }
    out
}

fn window_json(window: Option<UsageWindow>, taken_at: i64, now: i64) -> Value {
    let Some(w) = window else {
        return Value::Null;
    };
    let resets_at = w.reset.map(|r| taken_at + r.total_minutes() * 60_000);
    json!({
        "pct_left": w.pct_left,
        "resets_at_ms": resets_at,
        "reset_passed": resets_at.is_some_and(|at| at <= now),
    })
}

fn to_json(rows: &[Row], now: i64) -> Value {
    let profiles: Vec<Value> = rows
        .iter()
        .map(|row| {
            let entry = row.entry.as_ref();
            let success = entry.and_then(|e| e.success);
            json!({
                "id": row.profile.id,
                "name": row.profile.name,
                "agent": row.profile.agent.label(),
                "active": row.profile.active,
                "status": status_label(outcome(row)),
                "source": origin_label(row.origin),
                "error": row.error,
                "attempted_at_ms": entry.and_then(|e| e.attempt).map(|a| a.at_ms),
                "updated_at_ms": success.map(|s| s.at_ms),
                "five_hour": success.map_or(Value::Null, |s| window_json(s.snapshot.current, s.at_ms, now)),
                "weekly": success.map_or(Value::Null, |s| window_json(s.snapshot.weekly, s.at_ms, now)),
            })
        })
        .collect();
    json!({ "now_ms": now, "profiles": profiles })
}

#[cfg(test)]
mod tests;
