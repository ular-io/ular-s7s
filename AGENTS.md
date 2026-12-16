# Repo Agent Notes

s7s is a Rust terminal UI (ratatui/crossterm) for browsing, searching, renaming,
and resuming coding-agent sessions (Claude Code, Codex, Antigravity) across
multiple profiles, plus a `s7s session` CLI that projects stored session context.
It reads each agent's on-disk session storage directly, so much of its behavior is
coupled to external CLI formats that can change on upgrade.

## Routing: read before you change

Read only the document for the area being changed. Use
[architecture.md](./docs/architecture.md) when a change crosses areas or the
owning module is unclear. Use [backlog.md](./docs/backlog.md) only for feature
planning; backlog entries are not implementation authorization.

| If you change… | Read first |
| --- | --- |
| Rename / session-title | [session-title-compat.md](./docs/session-title-compat.md) + [testing.md](./docs/testing.md) |
| Usage display / parsing / sharing across instances / `s7s usage` CLI (`src/usage.rs`, `src/usage/`, `src/usage_cli.rs`, `src/ui/shared_cache.rs`) | [usage-display.md](./docs/usage-display.md) |
| Profiles / env injection (`CLAUDE_CONFIG_DIR` / `CODEX_HOME`) | [profiles.md](./docs/profiles.md) |
| Model list / New Session model dropdown | [models.md](./docs/models.md) |
| Session folder (`Change Folder`, `session change-folder`, resume with a missing folder, `src/session_folder.rs`, `src/session_workspace.rs`, `src/ui/overlays/missing_folder.rs`, `scan::apply_workspace_cwd`) | [session-folder.md](./docs/session-folder.md) + [testing.md](./docs/testing.md) |
| Scratch workspace (`src/scratch.rs`, folder dropdown `[SCRATCH]` row) | [architecture.md](./docs/architecture.md) §Scratch workspace + [testing.md](./docs/testing.md) |
| Session context (`src/session_context/`, `s7s session` CLI, New Session with Context, context-source navigation in `src/ui/context_jump.rs`) | [session-context.md](./docs/session-context.md) |
| Full-content search (`src/full_search/`, `src/ui/full_search/`, `ctrl+/`) | [session-context.md](./docs/session-context.md) §Full-content search + [ui-style-guide.md](./docs/ui-style-guide.md) |
| Session deletion (`src/session_delete.rs`, shared by the TUI action and `s7s session delete`) | [session-context.md](./docs/session-context.md) §Delete + [testing.md](./docs/testing.md) |
| Work handoff (`src/session_handoff.rs`, `s7s session handoff`) | [session-context.md](./docs/session-context.md) §Handoff + [testing.md](./docs/testing.md) |
| TUI layout / panel focus / visual style | [ui-style-guide.md](./docs/ui-style-guide.md) |
| Markdown answer rendering in Detail (`src/ui/components/markdown.rs`, `src/ui/components/markdown/`, `md_*` roles in `src/theme/markdown.rs`) | [ui-style-guide.md](./docs/ui-style-guide.md) §Markdown answers |
| Session bookmarks / Ctrl+B / bookmark filter (`src/bookmarks.rs`, `src/ui/bookmarks.rs`) | [bookmarks.md](./docs/bookmarks.md) + [ui-style-guide.md](./docs/ui-style-guide.md) |
| Live-session markers, attach / terminate-and-resume dialog, and live-session blocking (Claude background / open elsewhere, agy presence locks) / `claude agents --json` (`src/agent_status.rs`, `src/agent_status/`, `src/ui/agent_status.rs`, `src/ui/overlays/attach.rs`) | [background-sessions.md](./docs/background-sessions.md) |
| Workspace pane / workspace edit dialog / open-workspace scope / `ctrl+w` palette rows (`src/workspaces.rs`, `src/ui/workspace/`) | [workspaces.md](./docs/workspaces.md) + [ui-style-guide.md](./docs/ui-style-guide.md) |
| Multi-instance saving / `ctrl+u` reload of app-owned stores (`src/store_lock.rs`, `src/ui/reload.rs`) | [workspaces.md](./docs/workspaces.md) §Multiple running instances + [profiles.md](./docs/profiles.md) (usage/model caches: [usage-display.md](./docs/usage-display.md) §Sharing) |
| Terminal lifecycle, paste handling, text input/cursor/truncation (`runtime/terminal.rs`, `ui/paste.rs`, `ui/components/{input,text}.rs`) | [terminal-input-hardening.md](./docs/terminal-input-hardening.md) |
| Release process | [releasing.md](./docs/releasing.md) |

For past reasoning, prefer `git log -- <path>`, `git blame`, and `git show`.
Completed plans and chronological change logs are intentionally not kept as
active documentation.

## Critical rules

### Security, privacy, language

- **Public repository.** Never hard-code or commit personal local settings
  (absolute paths, local folder names), secrets (API keys, tokens), or other
  sensitive personal information in code or documentation.
- **English only.** All committed source, comments, documentation, and commit
  messages must be written in English. Comments give an agent context; do not
  restate what the code already makes obvious. Any file containing Korean may be
  added to `.gitignore` only after the user approves.

### Source file size

- A source file (`*.rs`, counted with `wc -l`, inline `#[cfg(test)]` modules
  included) is at most 500 lines. Generated files are exempt.
- The limit is enforced **incrementally, only on files a change already
  edits**. Many existing files are over it; do not split files the change does
  not otherwise touch, and do not open a bulk split.
  - New file: at most 500 lines.
  - Edited file at or under 500: stays at or under 500. If the change would push
    it over, split it in the same change.
  - Edited file over 500: bring it to 500 or fewer in the same task. Split by
    responsibility into sibling modules (tests by topic, e.g.
    `src/ui/new_session/combo_tests.rs`), not by line count.
- Do the split first: moves only, no logic edits, `scripts/check.sh` passing,
  before starting the behavior change.
- Do not keep a list of over-limit files in documentation; it goes stale.
  Find them with
  `find src -name '*.rs' -exec wc -l {} + | awk '$1 > 500 && $2 != "total"'`.

### Compatibility with external CLIs

- Assume an agent CLI upgrade may have changed its storage structure or rename
  method. When the storage structure changes, update the code and its owning
  document in the same change.
- An external CLI rename is trusted only when the actual storage file
  modification is verified — a successful exit code is not enough.
- Usage/model probes add the probe folder's trust record to each CLI's own
  config (`src/probe/trust_record.rs`). On upgrade, re-verify that a record
  written from outside is honored and survives the CLI's next save
  ([usage-display.md](./docs/usage-display.md)).

### Verification

Every code change must pass `scripts/check.sh` (`cargo fmt --all -- --check`,
`cargo test -q`, `cargo clippy --all-targets --all-features -- -D warnings`,
`cargo build --release`) and then install `target/release/s7s` to
`~/.local/bin/s7s` (`mkdir -p ~/.local/bin && install -m 755 target/release/s7s ~/.local/bin/s7s`)
so the next `s7s` launch runs it. A running instance keeps the old binary
until it is restarted; say so when reporting. The changes below additionally require a manual check —
automated tests alone are insufficient. [testing.md](./docs/testing.md) is the
authoritative matrix; the essentials:

- **Rename / session-title**: manual CLI verification (do not stop at `cargo test -q`).
- **Session deletion**: delete a disposable session and confirm every codex store
  is empty afterwards, not just the rollout file ([testing.md](./docs/testing.md) Codex section).
- **Usage parsing**: `--usage-probe` cross-check against the real CLI screen (do not misread absolute times vs. countdowns).
- **Model list**: `--model-probe` cross-check against `/model`, `codex debug models`, `agy models` (the CLIs accept invalid model names — agy silently falls back — so s7s owns list accuracy).
- **Rewind/backtrack parsing** (claude `parentUuid`, codex rollout segments /
  legacy `thread_rolled_back`, agy replayed user step indices): rewind in the
  real CLI and compare the saved-file diff against the s7s preview. Agy truncates its DB but may retain
  the abandoned transcript suffix, which must be reduced before detail and
  assistant-search parsing.
- **Context / list turn selection**: `cargo test real_data_turn_parity -- --ignored --nocapture` (List Q count == Detail == CLI turn count); re-verify initial-prompt injection on CLI upgrade.
- **Full-content search / raw prefilter**: `cargo test --release real_data_full_search -- --ignored --nocapture` (0 sessions dropped by the prefilter), plus a PTY check of streaming, stop, and exit.
- **New Session dialog layout**: `cargo build --release` is mandatory, plus a PTY/TUI visual check.
- **Terminal lifecycle / paste / text editing**: real-terminal paste, exit, and handover checks, plus the `S7S_PANIC_PROBE=1` panic-restore check — [testing.md](./docs/testing.md#terminal-lifecycle-and-paste-checks).

## Current hazards

- The standing risk is external-CLI drift: storage layouts, option behavior, and
  screen output can change between CLI versions even under identical flags. Treat
  every parser and probe as version-specific and re-verify on upgrade.
- Some paths have only been validated indirectly (e.g. agy contextual launch and
  real-kitty `ctrl+shift+n`). Current gaps are tracked in
  [backlog.md](./docs/backlog.md); the detailed procedures live in
  [testing.md](./docs/testing.md).
- **Claude Code background sessions** (2.1.x daemon; `←` on an empty prompt
  forks the session under a new id) make `claude --resume <id>
  --dangerously-skip-permissions` exit 1 while their worker is alive. s7s marks
  them `Ⓑ` (and `Ⓞ` for Claude or agy sessions open in another terminal;
  Codex cannot be detected and is not marked), offers Attach for `Ⓑ` and
  Terminate & Resume (SIGTERM to the other terminal's process) for `Ⓞ` instead
  of resume (Cancel focused), and refuses delete/rename for both; see
  [background-sessions.md](./docs/background-sessions.md).
- **Codex 0.159 stores a rewind as a new rollout segment**, not as a
  `thread_rolled_back` marker: `rollout-<ts>-<thread id>_<segment id>.jsonl`,
  whose `session_meta.history_base` names the ordinal the thread's history is
  cut at (observed from the VS Code extension on 0.159.2 and 0.160.0; the
  app-server request is now `thread/revert`). The earlier file keeps the
  abandoned turns. `parser/codex/segments.rs` folds the files back into one
  session; without it the thread is listed twice and `s7s session show <id>`
  fails as ambiguous. Still unconfirmed: whether the terminal TUI's esc-esc
  rewind writes the same form, and how `end_ordinal_exclusive` behaves across a
  second rewind (no chained segment seen on disk yet). The legacy marker is
  still decoded for older rollouts.
- **Codex 0.162.1 compresses inactive rollouts to `.jsonl.zst`.** Scan both
  representations, prefer the plain file when both coexist, and read through
  `parser/codex/rollout.rs` without expanding files on disk. A stale source path
  can switch representations while the TUI is open. Rewind predecessors may
  also be compressed; deletion must reach every physical variant, not just the
  one selected for listing. See [session-context.md](./docs/session-context.md).
- **Codex 0.153's migration into `thread_history_*.sqlite` has now run on a real
  store** (0.155.0: 506 of 532 threads at `history_mode = paginated`). It is a
  projection, not a replacement: each row keeps the rollout byte offset it was
  built from, the JSONL rollouts stay complete, and list/detail parsing is
  unchanged — the real-data parity run over 896 sessions reports 0 mismatches.
  The migration retains JSONL but rewrites event representations; byte sizes and
  line counts are not preservation invariants. On future migrations, compare
  assistant/search/work content as well as session and Q counts: turn parity
  alone cannot detect missing assistant text. See
  [session-context.md](./docs/session-context.md) for the decoder contract.
- **A Codex session now lives in more stores than its rollout file**, and each
  CLI version can add one. Deleting a session has to reach `threads` in
  `state_*.sqlite` and the `thread_history_*.sqlite` tables as well, or the
  deleted session's title and turns stay readable; this is why both rename and
  delete ask the app server first (`src/codex_app_server.rs`). Re-derive the
  method names from `codex app-server generate-json-schema` after an upgrade.
