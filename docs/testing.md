# Testing Guide

> Status: Current
> Read when: Verifying any code change or revalidating after an external CLI upgrade.
> Entry point: `scripts/check.sh`

This is the authoritative verification matrix for the repository. `AGENTS.md`
carries only the concise routing rules and defers here for the full procedure.

Much of s7s depends on the internal storage structures and screen output of
external agent CLIs, so testing must not end with "passing unit tests." Match
the change area below and run every check listed for it.

## Verification matrix by change area

| Change area | Required checks beyond the baseline | Details |
| --- | --- | --- |
| Any code change (baseline) | `scripts/check.sh` — `cargo fmt --all -- --check`, `cargo test -q`, `cargo clippy --all-targets --all-features -- -D warnings`, `cargo build --release` | this doc |
| Rename / session-title | Manual CLI verification — external rename is trusted only when the actual storage file change is observed | [session-title-compat.md](./session-title-compat.md), §Manual verification below |
| Usage parsing / usage display | `--usage-probe` cross-check against the real CLI screen (do not misread absolute times vs. countdowns) | [usage-display.md](./usage-display.md) |
| Usage sharing across instances (`usage/shared.rs`, `ui/shared_cache.rs`), `s7s usage` (`usage_cli.rs`), or PTY probe teardown (`probe/pty.rs`) | Two release windows: `ctrl+u` in one updates the other's ages within ~1s without input; a second `ctrl+u` within a minute reports `usage is up to date` and starts no CLI; no probe process stays in state `E` afterwards (`ps -axo stat,ppid,command \| awk '$1 ~ /E/'`); for `s7s usage`, the checks in [usage-display.md](./usage-display.md) §Verification Methods | [usage-display.md](./usage-display.md) §Sharing results across running instances |
| Probe working directory / trust handling (`probe/{trust_record,trust}.rs`) | `--usage-probe` **and** `--model-probe` from a folder whose `.claude/settings.json` pre-approves permissions (the case that used to fail): every profile must come back `Ready`. To cover the trust record, with no CLI or s7s running, remove the probe folder's record from all three configs and switch off any trusted ancestor (claude: `projects["<home>"].hasTrustDialogAccepted = false`); `--usage-probe` must return `Ready` for every agent, and afterwards the claude record is `{"hasTrustDialogAccepted": true}`, the probe folder is the **first** agy `trustedWorkspaces` element (agy's own approval appends), and the codex table is at the end of `config.toml`. A second run must leave the codex/agy files unmodified. Restore the ancestor trust afterwards. The dialog fallback is not reached once the record exists; check its key handling by running the CLI in a scratch folder with no trusted ancestor and comparing the screen with the fixtures in `probe/trust.rs` (claude 2.1.318: `No, exit` selected first) | [usage-display.md](./usage-display.md) |
| Model list / New Session model dropdown | `--model-probe` cross-check against `/model`, `codex debug models`, `agy models` (the CLIs do not reject invalid model names — agy silently falls back — so s7s owns list accuracy) | [models.md](./models.md) |
| Rewind / backtrack parsing (claude `parentUuid` branch, codex rollout segments with `history_base` and legacy `thread_rolled_back`, agy replayed user step indices) | Perform a real rewind in the CLI and compare the saved-file diff against the s7s preview. For codex, confirm a new `_<segment id>` rollout appeared, the thread is listed once, and its turns match `thread/turns/list` from `codex app-server`. For agy, verify that the truncated DB and transcript suffix reduction agree, including answers, work, and assistant search results | [session-context.md](./session-context.md) |
| Compaction parsing (claude `compact_boundary` / `isCompactSummary`) | Run `/compact` in a real session, then confirm s7s still lists the turns recorded before the boundary and does not count the summary as a question | [session-context.md](./session-context.md) |
| `s7s session` mutating subcommands (`rename`, `delete`, `change-folder`) | Run against disposable sessions and confirm the on-disk effect, not just the exit code | §Session CLI mutation checks below; §Session folder checks |
| `s7s session handoff` | Park one disposable handoff per agent and confirm the store, the profile scoping, and that the new session did not act | §Session handoff checks below |
| Session context parser (`src/session_context/`) or list parser turn selection | `cargo test real_data_turn_parity -- --ignored --nocapture` (List Q count == Detail == CLI turn count); re-verify initial-prompt injection on CLI upgrade | §Session context checks below |
| Full-content search (`full_search/`, `ui/full_search/`) | `cargo test --release real_data_full_search -- --ignored --nocapture` (0 `MISSED`; times each query), then a release PTY check: `ctrl+/` (tmux sends it as `ctrl+7`) and the palette entry open the prompt; Enter moves focus to the table while matches stream in without moving the cursor; `↑`/`↓` updates the match box; Esc shows `[Stopped · N matches found · Esc: Back]` and the count stops; a second Esc restores the list; `→` `→` opens Detail on the matched turn | [session-context.md](./session-context.md) §Full-content search |
| CLI full-content search (`session search --full`) | `cargo test --test session_search` uses an isolated store to check snippets, metadata filters, scan order before `--limit`, metadata-only exclusions, and invalid query/option exit codes. In the release CLI, compare `--limit 1` with the first result of `--limit 0`, and verify the printed turn with `session show <ID> --turn N`. No TUI is started by this command. | [session-context.md](./session-context.md) §Search |
| Session activity time / Updated ordering | `cargo test real_data_index_snapshot -- --ignored --nocapture`; compare Updated against the real CLI record, then resume and exit without input and verify it is unchanged | §Session activity checks below |
| Session folder override (`Change Folder`, `session change-folder`, `session_folder.rs`, `scan::apply_workspace_cwd`) | CLI dry-run/batch/refusal/store-preservation checks, TUI refresh, and real resume `pwd` checks for Claude/Codex; set the original folder back. Confirm Antigravity is refused | §Session folder checks below · [session-folder.md](./session-folder.md) |
| Scratch workspace (`scratch.rs`, the folder dropdown `[SCRATCH]` row) | Start a session on the `[SCRATCH]` row, write a file into the folder from inside the session, exit, and start again: the file must be gone and both policy files present with their current text. Confirm the agent asks for a target directory instead of writing there or picking its own path | [architecture.md](./architecture.md) §Scratch workspace |
| Markdown answer rendering, `md_*` derivation, or a new built-in theme (`ui/components/markdown.rs`, `theme/markdown.rs`) | `cargo test markdown_theme_gallery -- --ignored --nocapture` writes `gallery.html` (one sample in every built-in theme) and `colors.json` under the system temp dir; open the page and check that heading bars, inline code, and the five alert labels are visible and distinct in every theme. The contrast targets are asserted by the regular tests | [ui-style-guide.md](./ui-style-guide.md) §Markdown answers |
| New Session dialog layout / UI | `cargo build --release` is **mandatory**, plus a PTY/TUI visual check (at 80 columns too: each combo's `▾` at the inner right end in its border color, values and the Folder cursor left of it, popups joined in accent) | [ui-style-guide.md](./ui-style-guide.md) |
| Panel focus / TUI style | Manual TUI or PTY visual check | [ui-style-guide.md](./ui-style-guide.md) |
| Session bookmarks / Ctrl+B | Release TUI/PTY: toggle in Session and Detail, restart to verify persistence, run the bookmark filter, and inspect `♥ ` at narrow/wide widths | [bookmarks.md](./bookmarks.md) §Verification |
| Live-session markers (`agent_status.rs`, `ui/agent_status.rs`) | Release TUI: create a disposable `claude --bg` session, confirm `Ⓑ` appears and its Prompt legend moves from working to done within 30 s (or after `ctrl+u`), then `claude stop` and confirm the marker clears; open a disposable Claude session and a disposable agy conversation in another terminal and confirm `Ⓞ` appears and clears after each exits; press Enter on each: `Ⓑ` opens the Attach dialog with Cancel focused (Attach, then `ctrl+z` returns to s7s), `Ⓞ` opens the Terminate & Resume dialog with Cancel focused (Cancel changes nothing; Terminate & Resume ends the other terminal's CLI and resumes in s7s, and the session then shows every turn); `ctrl+d`/`ctrl+r` and `s7s session delete|rename` are refused for both; re-check the `agents --json` fields and the resume table on a CLI upgrade | [background-sessions.md](./background-sessions.md) §Verification |
| App-owned store saving / `ctrl+u` reload (`store_lock.rs`, `ui/reload.rs`, profile/workspace commits) | Two release instances on `s7s demo`: add a workspace in each without reloading and confirm `workspaces.json` holds both; `ctrl+u` in each shows the other's workspace while its own open workspace stays; repeat for a profile | [workspaces.md](./workspaces.md) §Multiple running instances · [profiles.md](./profiles.md) |
| Workspace pane / edit dialog / scope / `ctrl+w` | Release PTY on `s7s demo`: `←` from the session list, add a workspace with `+` and from `[NEW WORKSPACE]` (Save and Cancel), confirm the pane lists names in text order and a rename moves the row, open `Folders`, toggle and filter folders, close with Enter/Esc/Tab and check the combo summary (names and `N folders` stop left of the `▾` at the inner right end), type includes/excludes and watch `Matches` (the list changes only on Save), delete one, open/close via `ctrl+w` (lands on Session), restart with a workspace open and confirm "All" opens, check the checklist popup on 24- and 40-row terminals (stops at the terminal bottom, fixed while typing a query, dialog bottom border intact), and check 80- and 120-column terminals (Prompt hidden / kept beside the pane, status-bar keys not cut) | [workspaces.md](./workspaces.md) §Verification |
| Global refresh (`Ctrl+U` / palette Refresh All) | Release PTY with a deliberately slow session-storage read: navigate, search, repeat refresh, and exit before completion; verify completion preserves selection and Detail, and dialogs/mutations cannot apply stale snapshots | §Global refresh checks below |
| Keyboard protocol / input | kitty-protocol PTY checks and tmux/legacy fallback | §Keyboard protocol checks below |
| Terminal lifecycle / bracketed paste / grapheme editing | Fault-injection lifecycle tests + paste-routing tests, plus the real-terminal checks below | §Terminal lifecycle and paste checks · [terminal-input-hardening.md](./terminal-input-hardening.md) |
| Storage structure change | Update code and the owning document together; consider whether `CACHE_VERSION` must bump | [session-title-compat.md](./session-title-compat.md) |
| CLI flags / subcommands / `s7s <dir>` startup | `runtime::tests` parse cases, plus a run of the release binary: `s7s <dir>` opens the dialog on that folder, and a wrong path / a subcommand combination exits 2 before the scan | [architecture.md](./architecture.md) |

## Global refresh checks

Use disposable generated data (`s7s demo`) rather than slowing down a real store.
After the initial TUI scan, append a user turn to a demo transcript so the next
scan has a visible result. Delay a storage read for several seconds: on Unix,
create a `.json` FIFO under the demo Claude `sessions` metadata directory, press
`Ctrl+U`, and open its writer without closing it. The scan blocks on that file;
writing `{}` and closing the writer releases it. Remove the FIFO after the check.
A large changed transcript is another option when a FIFO is unavailable.

1. During scanning, move the cursor, enter a keyword, and switch screens. Each
   must visibly respond before the scan completes. Repeat `Ctrl+U`: it must
   merge into the active scan instead of launching another.
2. Wait for completion without further input. The list must refresh on its own,
   keep the current selection/filter, and preserve the Detail target and turn.
3. Open rename/delete/folder dialogs before completion. Results must wait until
   the dialog closes, so its stored target index cannot change underneath it.
4. Complete a mutation during refresh. Its result must not be replaced by the
   earlier snapshot, and no stale worker may publish its staged cache.
5. Exit during a slow scan and compare the PTY's terminal modes before/after.
   Shutdown must not wait for the worker.

`src/ui/refresh/tests.rs` (`ui::refresh::tests`) covers controlled in-flight input, repeat coalescing,
selection/profile identity, Detail navigation, dialog and handover deferral,
deletion invalidation, worker failure, and staged-cache acceptance/discard.

## Why unit tests are not enough

- External CLIs may change their storage file structures upon upgrades.
- The behavior might change even with the same option name.
- Even if the exit code is a success, the actual title event might not be written.
- Certain agents might have different rename behaviors between non-interactive and interactive environments.

## Unit test policy

Tests that need a store on disk take a fresh folder from
`ui::test_support::TempBookmarkStore` (process id + an atomic counter). A
clock-only name collides across parallel tests on macOS, where the clock
reports microseconds, and one test then overwrites or deletes another's store.

Tests for the rename/session-title code must cover the following:

- Whether explicit renames take precedence over automated titles
- Whether the title is overwritten based on ID when reapplying the cache
- Whether the meta file paths for each agent are correct
- Whether fallback writing is avoided (not duplicated) when CLI rename succeeds
- Whether it falls back to a direct storage update when CLI rename fails

## Current automated coverage

- Claude meta JSON update
- Claude JSONL title event append
- Prevention of duplicate appends upon successful Claude CLI rename
- Codex `session_index.jsonl` update
- Codex sqlite `threads.title` update
- Antigravity `annotations/*.pbtxt` update
- Derivation of meta paths from profile roots (common to all three agents — rename tests use arbitrary roots)
- Aborting rename when the affiliated profile is not found (prohibiting fallback to the default path)

## Manual verification checklist

If rename/session-title logic has been changed or an external CLI has upgraded, manually verify the following:

1. Create a temporary session
2. Execute a title change
3. Verify the title change in the TUI list
4. Reopen the same session in the agent's original CLI
5. Verify the session title is retained
6. Rescan the list after restarting the app
7. Verify the title is retained even after `--rebuild-cache`

## Session CLI mutation checks

`rename` and `delete` change storage from outside the TUI, so an exit code is
not evidence. Use a disposable session rather than a real one.

1. Write a minimal transcript into a throwaway project folder of a real profile
   — for Claude, `~/.claude/projects/<encoded-cwd>/<uuid>.jsonl` with one `user`
   record carrying `cwd` and `sessionId`.
2. `s7s session list --folder <name>` must show it with its ID.
3. `s7s session rename <id> "<title>"` must print `before:`/`after:`, and the
   storage file must actually carry the new title (for Claude: `custom-title` and
   `agent-name` events appended, plus `name`/`nameSource` in
   `~/.claude/sessions/<id>.json`).
4. `s7s session delete <id>` **without** `--yes` must remove nothing, print the
   resolved target with every file it would delete, and exit 1.
5. `s7s session delete <id> --yes` must remove the transcript; a following
   `session list` must no longer find it.
   For a bookmarked target, verify its identity is removed from
   `~/.config/s7s/bookmarks.json` while other identities remain. Repeat from the
   TUI Detail view. A cancelled delete must retain both the session and bookmark.
6. Remove the throwaway folder and any meta file the rename created.

Exit codes to confirm: 0 on success, 1 for an unresolved ID, a missing profile,
or a declined delete, and 2 for argument errors (a missing rename title, an
unknown `--agent`).

## Session folder checks

`Change Folder` only re-points a session; it moves no file and never rewrites a
transcript. Verify both halves of "the list and the launch directory agree".

1. Pick a disposable Claude or Codex session, open `:` → `Change Folder`, and set
   a different existing folder. The list column must change immediately.
2. Resume that session and run `pwd` inside it. It must print the new folder, and
   the agent must have been told the folder changed (claude prints an
   `Environment update` naming the previous folder).
3. Open `Change Folder` again and set the original folder back. The list must
   return to its earlier value.
4. Confirm `~/.config/s7s/session_workspaces.json` holds one record per changed
   session and that deleting such a session removes its record.
5. Select an Antigravity session: the palette row must be dimmed, and triggering
   it must refuse with a reason instead of opening the dialog.
   Resume a disposable Claude or Codex session whose folder was removed:
   `Folder Not Found` must open with `Choose Folder` focused, Cancel and Esc
   must change nothing, and Choose Folder must open `Change Folder` on the
   nearest existing folder; saving must change the list column and resume the
   session in the chosen folder. An Antigravity session with a removed folder
   must show only the `Cannot Resume` alert.
6. Run `session change-folder <ID> --to <DIR> --dry-run`: verify the full
   before/after paths and confirm the folder store is unchanged. A real write
   must be visible in `session show`, `session list`, and an open TUI after
   `Ctrl+U`. Confirm the transcript bytes stay unchanged until actual resume.
7. Change a Claude and a Codex session in one batch. Verify both mappings and
   that unrelated mappings survive; passing a duplicate ID must count it once.
   Missing/ambiguous IDs, missing profiles, a nonexistent destination, a file
   destination, and a mixed Antigravity batch must write nothing. Corrupt or
   newer-version stores must not be overwritten.
8. Resume disposable sessions from the saved destination with the real Claude
   and Codex CLIs and check `pwd`; then set their original folders back. If
   using non-interactive CLI resume for this probe, also verify the s7s launcher
   consumes the scanned cwd rather than the transcript's original directory.
9. Concurrent TUI/CLI/handoff writes and deletion cleanup must retain every
   unrelated mapping. Automated coverage:
   `session_cli::change_folder::tests`,
   `session_workspace::tests::concurrent_batches_and_deletion_preserve_unrelated_mappings`,
   and the existing `ui::overlays::tests::change_folder_*` checks.

On an agent CLI upgrade, re-run the resume comparison behind the table in
[session-folder.md](./session-folder.md): start a disposable session in one
folder, resume it from another, and check whether the working directory follows
the launch folder. That table decides which agents the feature is offered for.

## Session handoff checks

`handoff` starts a real agent session, so this needs one disposable handoff per
agent. Delete each one afterwards.

1. `echo "probe" | s7s session handoff --title 'probe' --agent <AGENT>` from a
   project directory. The printed profile must belong to that agent — a
   `codex/builtin-claude` line means the profile scoping regressed and a rename
   just wrote into another account's config root.
2. Check that no store of another agent was touched:
   `~/.claude/session_index.jsonl` and `~/.codex/annotations` must not exist.
3. `s7s session show <id> --turn 1 --user-only` must contain the body, the
   `## Handoff source` block, the stop instruction, and the envelope **last**.
4. `s7s session search HAND-OVER` must list it. A miss means the title never
   reached the search blob (see the claude registry note in
   [session-title-compat.md](./session-title-compat.md)).
5. For Antigravity, pass `--folder` with a project other than the source folder,
   then confirm `s7s session list --folder <basename>` finds the new session and
   its cwd survives a forced-cache-rebuild test. Create a second handoff in the
   same folder and confirm both ids retain that folder.
6. The new session must have acted on nothing: one turn, an acknowledgement only,
   and no file created in the folder.
7. Re-measure the instruction when a CLI is upgraded: hand off a body that asks
   for a file to be written in a temp directory, with restriction flags removed,
   and confirm the file is absent.
8. `s7s session delete <id> --yes` for each probe, and confirm its entry is gone
   from `~/.config/s7s/session_workspaces.json`.

## Agent-specific manual checks

### Claude

- Run `claude --resume <id> --name <title> -p --output-format json`. On 2.1.263 it **exits with an error** (`No deferred tool marker found in the resumed session`) and writes the events anyway — judge by the file, never the exit code
- Check if `custom-title` / `agent-name` events appear in the JSONL
- Check that no `~/.claude/sessions/<sessionId>.json` was created. That directory is keyed by process id (`<pid>.json`); a session-id file would be one only s7s reads
- Verify that the `/rename ...` prompt is still blocked in non-interactive environments

### Codex

- **Compressed rollouts (0.162.1+):** create a disposable session, compress its
  rollout to `<original>.jsonl.zst`, and remove only that disposable plain copy.
  `session list`, keyword search, Detail/`session show`, and bootstrap context
  must still expose the same turns, assistant text, and work entries. Check
  against the real CLI's `thread/turns/list` as well; list/detail parity alone
  cannot detect a session omitted from both views. Confirm the compressed bytes
  are unchanged by s7s reads and rename, and that s7s writes no expanded file.
  Verify duplicate variants list once with the plain file preferred; repeat
  with a compressed rewind predecessor and with a compressed latest segment.
  A fork referencing that segment's storage id must retain the inherited turns;
  deleting the fork must leave the source thread and its files readable.
  Rename through both the app server and the forced fallback, then delete the
  disposable thread and verify both physical variants plus all stores below
  are empty. Unit coverage: `scan::tests::compressed`,
  `parser::codex::rollout::tests`, and existing segment tests.
- Check `threads.name` in `~/.codex/state_*.sqlite` — this is the column the codex CLI displays, so it is the one that decides success
- Check `thread_name` in `~/.codex/session_index.jsonl` (append-only: read the **last** record for the id)
- Confirm the CLI agrees, without opening the TUI: `codex app-server` over stdio, `initialize` then `thread/list`, and compare the thread's `name`
- Exercise the fallback too: `ULAR_CODEX_BIN=/nonexistent s7s session rename <id> "<title>"` must still land in both stores
- Re-derive the app-server contract after a codex upgrade: `codex app-server generate-json-schema --out <dir>`, then grep `ClientRequest` for the methods s7s sends (`thread/name/set` and `thread/delete` on 0.155.0)
- `local_thread_catalog` in `~/.codex/sqlite/codex-*.db` is **not** an s7s target for either action — that database has no `threads` table, codex leaves a renamed row stale and marks a deleted one `missing_candidate` on its next scan
- Verify any changes in the behavior of non-interactive `codex exec resume <id> "/rename ..."`
- **Delete** must empty every store, not just the rollout file. After `s7s session delete <id> --yes`, confirm all four are clear: every rollout file of the thread (a rewound thread has an earlier file besides the `_<segment id>` one), `threads` in `state_*.sqlite`, `thread_items` / `thread_turns` / `thread_realtime_items` / `thread_history_projection_state` in `thread_history_*.sqlite`, and the records for that id in `session_index.jsonl`
- Exercise the delete fallback as well: `ULAR_CODEX_BIN=/nonexistent s7s session delete <id> --yes` must still clear the same four

### Antigravity

- Rewind in a disposable conversation, check before submitting anything, then
  submit a replacement prompt. The DB removes the old suffix; the transcript
  can append a user record at an already-used `step_index` while retaining
  abandoned records. The DB's last step bounds the transcript before that
  replacement exists. Confirm List Q
  count, Detail, and `session show` match the active DB turns after `Ctrl+U`, and
  abandoned answers/work are absent from Detail and assistant search. Also
  retain normal out-of-order planner responses/checkpoints; an index decrease
  alone must not remove them.
- `title:"..."` in `annotations/<id>.pbtxt` — the live store; a rename must land here, and a delete must take the file back
- `cache/conversation_metadata.json` must not grow: rename a session that has no entry there and confirm both the entry count and the file mtime are unchanged
- `summary.Title` for a session that *does* have an entry must still be refreshed
- Re-check whether `conversation_summaries.db` has become the live store (as of 1.1.27 it has not: 3 of 124 rows carry a title and none are recent)
- Reverify if `agy --print "/rename ..."` leaves actual rename traces
- Reverify if `--conversation <id>` actually uses the target session

## Session context / contextual launch checks

If session context (`src/session_context/` · `s7s session`) or New Session with Context paths have been changed, or if agent CLIs have upgraded, verify the following ([Details](./session-context.md)).

1. `cargo test real_data_turn_parity -- --ignored --nocapture` — Full real-data turn parity (list Q count == context turn count, claude/codex strict).
2. `s7s session show <actual ID>` — Verify that the reference output has no stop/wait/language instructions, and check each projection (`--turn`/`--user-only`/`--bootstrap`). Also spot-check `s7s session search <keyword>` (with/without `--folder`/`--agent`/`--profile`/`--limit`) against known sessions.
3. `s7s session show <handoff or contextual session ID>` — The header must carry `- Context source: <ID> (agent: …, profile: …)`, and the reference output must offer the origin's `session show` command; `--bootstrap` keeps the line but drops the offer. An origin that is deleted or in an unscanned profile must render `— source unavailable` with no offer, and must still exit 0.
4. Actual contextual launch (each agent): Check if the bootstrap prompt is recorded as a user turn in the transcript, if `s7s session show ... --bootstrap` succeeds, if there are no past tasks/file changes executed, and if the ready message is in the source user turn's primary language.
5. Check that the launched session does not contaminate the s7s list's Q count/preview/title/search (sessions with only a bootstrap are hidden from the list), and remains the same even after `--rebuild-cache`.
6. Reverify the initial prompt injection method upon CLI upgrade: claude/codex positional (`[prompt]`/`[PROMPT]`), agy `--prompt-interactive` (positional unsupported).
7. **On a codex upgrade, diff the record shape of a freshly written rollout** — codex 0.147 dropped the `event_msg` `user_message`/`agent_message` events in favor of one `item_completed` item stream, which silently removed every 0.147 session from the list. A record-name change is invisible to `cargo test -q` (fixtures still use the old names) and to the parity test (a session with zero turns is simply absent from both views), so compare the distribution directly:

   ```bash
   jq -r '"\(.type)/\(.payload.type // "-")\(if .payload.item.type then "["+.payload.item.type+"]" else "" end)"' \
     "$(ls -t ~/.codex/sessions/*/*/*/rollout-*.jsonl | head -1)" | sort | uniq -c | sort -rn
   ```

   Then confirm the session is listed with the right Q count: `s7s session search --agent codex --limit 3 ""`.

8. **After a claude upgrade, confirm a compacted session is still whole.** Run
   `/compact` in a disposable session, then check that `s7s session show <id>`
   still starts at the first question of the session, not at the compaction
   summary. The chain link s7s depends on is `logicalParentUuid` on the
   `compact_boundary` record; if the CLI renames or drops it, every compacted
   session silently loses its earlier half, and the parity test cannot see it
   (both views lose the same turns).

   ```bash
   jq -r 'select(.subtype=="compact_boundary" or .isCompactSummary) | "\(.type)/\(.subtype // "-") parent=\(.parentUuid) logical=\(.logicalParentUuid)"' \
     ~/.claude/projects/<encoded-cwd>/<id>.jsonl
   ```

## Session activity checks

When semantic activity parsing or Updated ordering changes:

1. Compare the latest active user timestamp and response-completion timestamp
   against the displayed Updated value for all three agents.
2. Resume each session and exit without input. Physical mtime/cache freshness may
   change, but Updated and list order must remain unchanged.
3. Submit a query and interrupt before completion. Updated must use the query
   timestamp.
4. Complete a response. Updated must advance to response completion.
5. For Claude rewind and Codex rollback, abandoned-branch timestamps must not
   affect Updated.

## Keyboard protocol checks

- Verify separate behaviors in kitty protocol-supported terminals: `ctrl+shift+n` → contextual, `ctrl+n` → ordinary.
- Verify the fallback to the `:` palette in legacy terminals · tmux.
- Verify that keyboard enhancement does not remain active after exit · agent handover (check if key inputs in the handed-over CLI are normal).

## Terminal lifecycle and paste checks

Contract and rationale: [terminal-input-hardening.md](./terminal-input-hardening.md).
Automated coverage (`scripts/check.sh`) is the grapheme, paste-routing, and
fault-injection lifecycle tests. The following need a real terminal — run them in
the primary terminal plus one legacy/tmux terminal and one kitty-protocol
terminal:

1. Paste multi-line text into every editable field (keyword `/`, rename `ctrl+r`,
   profile form, New Session folder, `:` palette, `!` terminal, `f` folder filter).
   Each must insert once and submit nothing.
2. In `!` terminal mode, a multi-line paste must keep only the first line, report
   it in the status line, and run nothing until a separate Enter keypress.
3. Verify grapheme editing: `←/→`, Backspace, and Delete must treat `é`
   (`e` + U+0301) and a ZWJ family emoji as one character.
4. Exit normally and confirm the parent shell has normal echo, cursor visibility,
   keyboard mode, and paste behavior. Repeat after each handover type (resume, new
   session, login, `!` terminal, Edit Config).
5. Force an unwind panic with the debug-only probe and confirm the terminal is
   restored **and** the panic message is readable on the main screen:
   `S7S_PANIC_PROBE=1 cargo run -- demo` (compiled out of release builds).
6. Confirm neither keyboard enhancement nor bracketed paste leaks into the child
   agent or the parent shell (`printf` a bracketed-paste sequence in the shell
   afterwards, or paste into the handed-over CLI).

A PTY harness can automate 1, 2, 4 and 5 by driving the release binary with
`\e[200~…\e[201~` sequences and comparing the pre/post `termios` of the slave fd.

## When to update tests and docs

Update tests and documentation together if any of the following changes:

- CLI options
- Session storage paths
- Title field names
- Session ID extraction methods
- Cache structure
- Rename success determination logic

## Related docs

- [UI Standard Style Guide](./ui-style-guide.md)
- [Session Title Compatibility](./session-title-compat.md)
- [Session Context](./session-context.md)
- [Terminal and Text Input Hardening](./terminal-input-hardening.md)
