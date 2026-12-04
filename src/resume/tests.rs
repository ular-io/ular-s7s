use super::*;
use crate::model::Agent;
use std::path::PathBuf;

fn profile(agent: Agent, path: &str) -> Profile {
    Profile {
        id: "p1".into(),
        agent,
        name: "Test".into(),
        path: PathBuf::from(path),
        oauth_token: None,
        active: true,
        shortcut: None,
        builtin: false,
    }
}

fn session(agent: Agent) -> Session {
    Session {
        agent,
        profile_id: "p1".into(),
        id: "abc".into(),
        source_path: None,
        cwd: PathBuf::from("/tmp/demo"),
        folder: "demo".into(),
        updated_at_ms: 0,
        ctime_ms: 0,
        size_bytes: 0,
        user_turns: Vec::new(),
        user_turn_timestamps_ms: Vec::new(),
        search_blob: String::new(),
        assistant_blob: String::new(),
        title_hint: None,
        title_fixed: false,
        context_source: None,
    }
}

#[test]
fn preview_prefixes_claude_config_dir() {
    let cfg = Config::load();
    let p = profile(Agent::Claude, "/home/u/.claude-team");
    let preview = preview_command(&session(Agent::Claude), &cfg, Some(&p));
    assert!(
        preview.contains("CLAUDE_CONFIG_DIR=/home/u/.claude-team claude"),
        "unexpected preview: {preview}"
    );
    assert!(preview.starts_with("cd /tmp/demo && "));
}

#[test]
fn preview_without_profile_or_env_unchanged() {
    let cfg = Config::load();
    let no_profile = preview_command(&session(Agent::Claude), &cfg, None);
    assert!(!no_profile.contains("CLAUDE_CONFIG_DIR"));

    // Antigravity does not support config directory environment variables; no prefixes added.
    let agy = profile(Agent::Antigravity, "/home/u/agy2");
    let preview = preview_command(&session(Agent::Antigravity), &cfg, Some(&agy));
    assert!(!preview.contains("/home/u/agy2"));
}

#[test]
fn sanitize_agent_env_strips_child_session_and_forces_persistence() {
    let mut cmd = Command::new("/bin/sh");
    cmd.arg("-c")
        .arg("printf '%s|%s|%s' \"${CLAUDE_CODE_CHILD_SESSION:-unset}\" \"${CLAUDE_JOB_DIR:-unset}\" \"${CLAUDE_CODE_FORCE_SESSION_PERSISTENCE:-unset}\"");
    // Replicate case where s7s is executed inside a Claude session running as a job.
    cmd.env("CLAUDE_CODE_CHILD_SESSION", "1");
    cmd.env("CLAUDE_JOB_DIR", "/tmp/jobs/0000");
    sanitize_agent_env(&mut cmd);
    let out = cmd.output().expect("spawn /bin/sh");
    assert_eq!(String::from_utf8_lossy(&out.stdout), "unset|unset|1");
}

#[test]
fn interrupted_by_user_detects_sigint_termination_and_shell_130() {
    use std::os::unix::process::ExitStatusExt;
    // Case where the shell itself exited due to SIGINT/SIGQUIT (wait status lower byte = signal).
    assert!(interrupted_by_user(&ExitStatus::from_raw(libc::SIGINT)));
    assert!(interrupted_by_user(&ExitStatus::from_raw(libc::SIGQUIT)));
    // Case where only the agent exited and the shell returned conventional 128+N status.
    assert!(interrupted_by_user(&ExitStatus::from_raw(130 << 8)));
    assert!(interrupted_by_user(&ExitStatus::from_raw(131 << 8)));
    // Normal exit and general errors are not user interrupts.
    assert!(!interrupted_by_user(&ExitStatus::from_raw(0)));
    assert!(!interrupted_by_user(&ExitStatus::from_raw(1 << 8)));
}

#[test]
fn preview_terminal_command_prepends_cd() {
    assert_eq!(
        preview_terminal_command(Path::new("/tmp/demo"), "git status", None),
        "cd /tmp/demo && git status"
    );
}

#[test]
fn terminal_command_exports_configured_editor() {
    // Always quoted so editor values with spaces stay a single assignment.
    assert_eq!(
        preview_terminal_command(Path::new("/tmp/demo"), "git commit", Some("code -w")),
        "export EDITOR='code -w' VISUAL='code -w'; cd /tmp/demo && git commit"
    );
    // Blank editor values leave the command untouched.
    assert_eq!(with_editor_env("git status", Some("  ")), "git status");
    assert_eq!(with_editor_env("git status", None), "git status");
}

#[test]
fn preview_new_session_prefixes_profile_env() {
    let cfg = Config::load();
    let p = profile(Agent::Codex, "/home/u/.codex-team");
    let preview = preview_new_command(
        Agent::Codex,
        Path::new("/tmp/demo"),
        &cfg,
        Some(&p),
        None,
        None,
    );

    assert_eq!(
        preview,
        "cd /tmp/demo && CODEX_HOME=/home/u/.codex-team codex --yolo"
    );
}

#[test]
fn preview_new_session_appends_model_flag() {
    let cfg = Config::load();
    // claude alias: appended to template tail, appearing after the env prefix.
    let preview = preview_new_command(
        Agent::Claude,
        Path::new("/tmp/demo"),
        &cfg,
        None,
        Some("fable"),
        None,
    );
    assert_eq!(
        preview,
        "cd /tmp/demo && claude --dangerously-skip-permissions --model 'fable'"
    );

    // agy display name: safely wrapped in single quotes despite spaces and parentheses.
    let preview = preview_new_command(
        Agent::Antigravity,
        Path::new("/tmp/demo"),
        &cfg,
        None,
        Some("Gemini 3.1 Pro (Low)"),
        None,
    );
    assert_eq!(
        preview,
        "cd /tmp/demo && agy --dangerously-skip-permissions --model 'Gemini 3.1 Pro (Low)'"
    );

    // Default (None) or empty strings do not append the flag.
    let preview = preview_new_command(
        Agent::Codex,
        Path::new("/tmp/demo"),
        &cfg,
        None,
        Some("  "),
        None,
    );
    assert_eq!(preview, "cd /tmp/demo && codex --yolo");
}

#[test]
fn initial_prompt_appends_shell_quoted_once() {
    let cfg = Config::load();
    let prompt = "<s7s-context-bootstrap>\nRun `s7s session show 'abc' --bootstrap`.\n</s7s-context-bootstrap>";
    let preview = preview_new_command(
        Agent::Claude,
        Path::new("/tmp/demo"),
        &cfg,
        None,
        None,
        Some(prompt),
    );
    // Quoted exactly once, appended after the template tail.
    assert!(preview.starts_with("cd /tmp/demo && claude --dangerously-skip-permissions '"));
    assert!(preview.contains("'\\''abc'\\''"));
    assert!(preview.ends_with("</s7s-context-bootstrap>'"));
}

#[test]
fn initial_prompt_orders_model_flag_before_prompt() {
    let cfg = Config::load();
    let preview = preview_new_command(
        Agent::Codex,
        Path::new("/tmp/demo"),
        &cfg,
        None,
        Some("gpt-5.3-codex"),
        Some("hello"),
    );
    assert_eq!(
        preview,
        "cd /tmp/demo && codex --yolo --model 'gpt-5.3-codex' 'hello'"
    );
}

#[test]
fn prompt_token_in_template_is_replaced_or_cleared() {
    // Explicit token: replaced with the shell-quoted prompt in place
    // (no agent-specific flag — the template author controls placement).
    assert_eq!(
        with_initial_prompt(Agent::Claude, "claude {prompt} --flag", Some("hi there")),
        "claude 'hi there' --flag"
    );
    // Token with no prompt collapses to an empty string (ordinary New Session).
    assert_eq!(
        with_initial_prompt(Agent::Claude, "claude --flag {prompt}", None),
        "claude --flag"
    );
    // No token, no prompt: byte-for-byte identical.
    assert_eq!(
        with_initial_prompt(Agent::Codex, "codex --yolo", None),
        "codex --yolo"
    );
    // Paths and flags in the template survive replacement.
    assert_eq!(
        with_initial_prompt(
            Agent::Antigravity,
            "agy --config '/tmp/a b' {prompt}",
            Some("q")
        ),
        "agy --config '/tmp/a b' 'q'"
    );
}

#[test]
fn antigravity_prompt_uses_prompt_interactive_flag() {
    // agy has no positional prompt: the initial prompt must go through
    // --prompt-interactive (verified against agy --help).
    let cfg = Config::load();
    let preview = preview_new_command(
        Agent::Antigravity,
        Path::new("/tmp/demo"),
        &cfg,
        None,
        None,
        Some("hello"),
    );
    assert_eq!(
        preview,
        "cd /tmp/demo && agy --dangerously-skip-permissions --prompt-interactive 'hello'"
    );
}
