# Architecture Map

> Status: Current
> Read when: A change crosses feature boundaries or its owning module is unclear.
> Entry points: `src/lib.rs`, `src/runtime.rs` (+ `src/runtime/{handover,terminal}.rs`), `src/ui/mod.rs`

This document maps current responsibilities and data flow. Feature contracts and
verification details belong to the domain documents routed from `AGENTS.md`.

## Execution modes

| Invocation | Owner |
| --- | --- |
| `s7s` | `runtime::run_loop` driving `ui::App` |
| `s7s <dir>` | `runtime::resolve_startup_dir` then the New Session dialog |
| `s7s session show/search/list/rename/change-folder/delete/handoff` | `session_cli::run` |
| `s7s --print`, `--rebuild-cache` | `runtime`, `scan`, `cache` |
| `s7s usage` | `usage_cli::run` (through `usage::spawn_fetch_shared`) |
| `s7s --usage-probe`, `--model-probe` | `usage`, `models`, `probe` |
| `s7s demo` | `demo` |
| `s7s version`, `-v`, `--version` | `runtime` |

`src/main.rs` is a thin binary shim. `src/lib.rs` exposes `run`; command parsing,
the event loop lives in `src/runtime.rs`, handovers in `src/runtime/handover.rs`,
and terminal ownership in `src/runtime/terminal.rs`.

## Session index flow

```text
ProfileStore
  -> scan profile-owned storage
  -> lightweight agent parser
  -> Session index
  -> cache/index.bin
  -> filter
  -> TUI list or `s7s session search`
```

- `profile.rs` owns agent/profile configuration roots. Storage paths must derive
  from `Profile.path`, never from a global default when a profile is known.
- `scan.rs` uses physical mtime only for cache freshness. Display ordering uses
  semantic activity time: the later of the last active user submission and last
  active response completion.
- `cache.rs` owns the versioned bincode index. Do not repeat the current cache
  version in documentation; change its constant when serialized meaning changes.
- `parser/codex/rollout.rs` owns plain/compressed rollout resolution and
  in-memory Zstandard decoding. Scanning, rewind predecessor selection, and
  detailed parsing share this boundary; a logical rollout is listed once even
  when `.jsonl` and `.jsonl.zst` coexist. Deletion enumerates both physical
  variants through `parser/codex/segments.rs::thread_files`.
- `filter.rs` applies keyword, agent, folder, and profile filters. The keyword
  index includes user text, title, folder, last assistant text, and sufficiently
  long session-ID tokens.
- `ui::App::rebuild_filtered` applies the bookmark filter, then the open
  workspace's scope (`App::retain_workspace_scope`), and stably groups
  bookmarked indices first. Each group preserves the scan's activity order;
  the parsed session vector and CLI projections are not reordered.
  The synthetic `[NO WORKSPACE]` scope excludes the union of saved workspace
  matches using lazy index membership, invalidated after session index or saved
  workspace changes. It shares scope application with folder-filter counts;
  see [workspaces.md](./workspaces.md).

## Parser boundaries

List parsing must remain lightweight. Detailed context parsing may reconstruct
assistant and tool records.

| Agent | List parser | Detailed parser | Active-path rule |
| --- | --- | --- | --- |
| Claude | `parser/claude/` | `session_context/claude.rs` | shared `events` decoder and `parentUuid` chain reduction |
| Codex | `parser/codex/` | `session_context/codex.rs` | shared `events` decoder; `segments::read_rollout` folds rewind segments; consumers apply legacy `thread_rolled_back` truncation |
| Antigravity | `parser/antigravity.rs` over SQLite | `session_context/antigravity.rs` over transcript JSONL | DB step bound and replayed user-step suffix reduction |

All parsers use `parser::{clean_turn, is_noise_turn}`. Claude and Codex event
decoders classify records without materializing tool payloads; detailed parsers
extract payloads from the raw records. Antigravity's list parser reuses
`session_context::antigravity::parse_turns_with_activity_for_db` for
last-assistant-text search indexing because that text is absent from its SQLite
store. This shares active-path filtering with Detail while keeping the two
storage decoders separate.

Invariant: List Q count, Detail turn count, and `s7s session show` turn count
must agree under the rules in [session-context.md](./session-context.md).

## Detailed context flow

```text
Session
  -> session_context::load
  -> agent detailed parser
  -> redaction and excerpt limits
  -> Detail UI / session CLI / handoff exporter / full-content search
```

- `session_context/model.rs` owns `SessionContext`, turns, entries, and
  completeness.
- `resolve.rs` resolves a source across agent/profile boundaries without unsafe
  fallback.
- `render.rs` owns reference, one-turn, and bootstrap text projections.
- `handoff.rs` is a compatibility adapter and Markdown exporter, not a second
  parsing implementation.

See [session-context.md](./session-context.md) before changing this flow.

## TUI ownership

`ui::App` owns cross-feature state and coordinates feature modules. Key handlers
enqueue in-place work through `AppEffect`; terminal-unmounting handovers remain
discrete request fields drained by `runtime`.

| Area | Owner |
| --- | --- |
| Screen/mode enums, screen switching, quit arming | `ui/modes.rs`, `ui/screen.rs` |
| Usage/model probe spawning and result application | `ui/probes.rs` |
| Re-reading `usage.json` / `models.json` saved by other instances, idle redraw tick | `ui/shared_cache.rs` |
| Shared frame, body layout, status bar | `ui/render.rs` |
| Header, usage spans, metadata grid and preview helpers | `ui/render/{header,usage,meta}.rs` |
| Session list/search/preview | `ui/session/` |
| Full-content search mode (prompt, streamed list, match box) | `ui/full_search/` (engine: `full_search/`) |
| Session screen workspace pane and the workspace edit dialog it opens | `ui/workspace/` |
| Detail screen | `ui/detail/` |
| New Session dialog | `ui/new_session/` |
| Profile screen/forms | `ui/profile/` |
| Filters, confirmation, help, theme, messages | `ui/overlays/` |
| Quick Command and terminal-command input | `ui/quick/` |
| Context-source navigation stack | `ui/context_jump.rs` |
| Bookmark actions and title decoration | `ui/bookmarks.rs` |
| Claude live-session status sweeps, markers, and live-session blocking | `ui/agent_status.rs` (CLI client: `agent_status.rs`, agy locks: `agent_status/agy.rs`, ending an `Ⓞ` holder: `agent_status/terminate.rs`) |
| Attach/Cancel dialog for a background session, Terminate & Resume/Cancel for a session open elsewhere | `ui/overlays/attach.rs` (handovers: `runtime::handover::handover_attach`, `runtime::handover::handover` with `terminate_holder`) |
| Choose Folder/Cancel dialog for a resume whose folder is gone | `ui/overlays/missing_folder.rs` (continues in `ui/overlays/change_folder.rs`; see [session-folder.md](./session-folder.md)) |
| Clipboard projections | `ui/copy.rs` |
| Paste routing | `ui/paste.rs` |
| Reusable input/modal/scroll/text primitives, Markdown body rendering | `ui/components/` |
| In-place external effects and refresh scheduling | `ui/effect.rs` |
| Background job receiver coordination | `ui/background.rs` |
| Global refresh snapshots and result application | `ui/refresh.rs` |

Pure state recomputation is not an effect. Usage/model results stay on `App`;
`BackgroundState` owns only receivers and in-flight coordination. The full
search follows the same split: `BackgroundState` holds its receiver and
cancellation flag, `App.full_search` its query and matches. Matches are keyed
by agent/profile/id (`refresh::SessionKey`), so a rescan or rebinding of
session indices never misattributes them.

`Ctrl+U` and palette Refresh All draw loading feedback before starting a session
scan worker. The worker scans all profiles, loads the Detail identity captured at
launch, and serializes its cache into a temporary sibling of `index.bin`.
The event loop continues handling input and polls results every frame or at
100 ms idle intervals. Repeated refresh requests merge until the completion
frame renders. Results preserve the current agent/profile/session selection,
filters, and navigation state rather than restoring the scan's starting cursor.
If the user has opened another Detail target, its already-loaded turns are
retained and only its index is rebound; the old target's turns are not applied.

Dialogs retain session/folder indices, so completed snapshots wait until Table
or Keyword mode with no pending effect, quit, or handover request. Session and
profile mutations and synchronous rescans invalidate the receiver. Accepted
snapshots publish the staged cache by rename; discarded or late snapshots remove
the temporary file without overwriting the current index. This keeps a completed
background scan from restoring deleted sessions or older title/folder data.

Resume, attach (`claude attach` for a background session), new session,
login, and terminal commands suspend the TUI, run
synchronously through `resume.rs`, then restore and rescan.

See [ui-style-guide.md](./ui-style-guide.md) for visual changes and
[terminal-input-hardening.md](./terminal-input-hardening.md) for input or
terminal ownership changes.

## Probe flow

- `probe/pty.rs` owns PTY lifecycle, screen capture, stabilization, and cleanup.
- `probe/trust_record.rs` writes the probe folder's trust record into each agent CLI's config before a probe spawns it.
- `probe/trust.rs` recognizes folder-trust dialogs (the fallback) and decides which key the probe may send to them.
- `probe/process.rs` owns process discovery and termination helpers.
- `usage.rs` and `models.rs` are independent clients and own their parsing.
- Probe children run in the fixed s7s probe directory, not the launch directory.

Validate both clients when changing shared probe behavior. Agent-specific rules
live in [usage-display.md](./usage-display.md) and [models.md](./models.md).

## Scratch workspace

`scratch.rs` owns `~/.config/s7s/scratch`, the working directory behind the fixed
`[SCRATCH]` row of the New Session folder dropdown. Sessions started there run
without a project.

- `runtime::handover::handover_new_session` calls `scratch::prepare` immediately before the
  handover: it deletes every direct entry except `AGENTS.md`/`CLAUDE.md`, then
  rewrites both from the source constants. An earlier session's leftovers must
  never become the next session's context — a stale `CLAUDE.md` in the working
  directory would be loaded by the agent CLI on startup.
- `prepare` deletes without a confirmation prompt, so it verifies the target is
  the scratch workspace instead of trusting the caller, touches direct entries
  only, and unlinks symlinks rather than following them.
- The policy text is the redirect mechanism, not the folder permissions: the
  agent runs as the same user and could restore any write bit. `AGENTS.md` holds
  the policy and `CLAUDE.md` imports it, so both agent families read one source.
  It must keep telling the agent to ask the user for a target directory —
  blocking writes without naming an alternative only moves the file somewhere
  unpredictable.
- `scratch::folder_label` renames the workspace to `[SCRATCH]` in the session
  list, the metadata grids, and clipboard projections; those keep the full path
  where they already showed one. `Session.folder` stays the raw basename, so the
  cached index, the folder filter identity, and the search blob are untouched.
- The dialog offers the workspace as a row outside `folders`/`ordered` and fills
  the input with its real path on selection, so confirming runs the ordinary
  validation and launch path. `folders` excludes the workspace so it cannot also
  appear as an ordinary folder once sessions exist there.

## Persistence ownership

| Path | Owner | Format |
| --- | --- | --- |
| `~/.config/s7s/config.toml` | user | TOML |
| `~/.config/s7s/themes/*.toml` | user | TOML |
| `~/.config/s7s/profiles.json` | app | JSON |
| `~/.config/s7s/models.json` | app | JSON |
| `~/.config/s7s/usage.json` | app | versioned JSON; last usage success and attempt per profile, shared by running instances |
| `~/.config/s7s/.usage-<profile id>.lock` | app | empty; per-profile probe lock (`flock`) |
| `~/.config/s7s/theme.json` | app | JSON |
| `~/.config/s7s/{quick,terminal}_history.json` | app | JSON |
| `~/.config/s7s/session_workspaces.json` | app | JSON; per-profile/session folder overrides and handoff cwd records |
| `~/.config/s7s/bookmarks.json` | app | versioned JSON; bookmarks keyed by agent/profile/session identity |
| `~/.config/s7s/workspaces.json` | app | versioned JSON; user-defined session scopes and the open one (unrelated to `session_workspaces.json`) |
| `~/.config/s7s/projects/` | app/user | directories |
| `~/.config/s7s/scratch/` | app | shared working directory, emptied on every launch |
| `<OS cache>/s7s/index.bin` | app | versioned bincode, mode `0600` |
| `<OS cache>/s7s/demo/` | app | disposable demo data |

Rule: user-edited configuration is TOML; app-owned state is JSON; the session
index is a disposable cache.

Several s7s instances may run at once. `profiles.json`, `workspaces.json`,
`session_workspaces.json`, `usage.json`, and `models.json`
are saved per change: lock (`store_lock::with_store_lock`), re-read, apply the
change by id, atomic replace. `bookmarks.json` re-reads before each toggle.
Profiles, workspaces, and bookmarks are not watched; an instance reloads those
three only at startup and on `ctrl+u` (`ui/reload.rs`). `usage.json` and
`models.json` are re-read once a second when their modification time changes
(`ui/shared_cache.rs`), and usage probes take a per-profile lock so two
instances never query the same profile at once (`usage/shared.rs`). Theme and
histories are not reloaded.
Folder overrides are re-read on each session scan, including `Ctrl+U`.

## Cross-cutting change map

| Change | Primary source | Required contract |
| --- | --- | --- |
| Scan, list, filter | `scan.rs`, `filter.rs`, `parser/*`, `cache.rs` | `session-context.md` when turn selection changes |
| Rename/title | `rename.rs`, `title.rs`, parser title paths | `session-title-compat.md` |
| Session bookmarks | `bookmarks.rs`, `ui/bookmarks.rs`, `filter.rs` | `bookmarks.md` |
| Claude live-session markers | `agent_status.rs`, `ui/agent_status.rs`, `ui/background.rs`, `ui/shared_cache.rs` (`App::idle_wait`) | `background-sessions.md` |
| Workspaces | `workspaces.rs`, `ui/workspace/*`, `ui/quick/registry.rs` | `workspaces.md` |
| Session deletion | `session_delete.rs` (shared by `ui/effect.rs` and `session_cli/`) | `session-context.md` §Delete |
| Session folder | `session_folder.rs`, `session_workspace.rs`, `session_cli/change_folder.rs`, `ui/overlays/change_folder.rs` | `session-folder.md` |
| Work handoff | `session_handoff.rs`, `config.rs` (`handoff_instruction`) | `session-context.md` §Handoff |
| Detailed context/CLI | `session_context/*`, `session_cli/` | `session-context.md` |
| Full-content search | `full_search/*`, `ui/full_search/*`, `ui/background.rs` | `session-context.md` §Full-content search, `ui-style-guide.md` |
| Usage/model probes | `usage.rs`, `usage_cli.rs`, `models.rs`, `probe/*` | `usage-display.md`, `models.md` |
| Profiles/env injection | `profile.rs`, `resume.rs`, `ui/profile/*` | `profiles.md` |
| TUI/input/terminal | `ui/*`, `runtime.rs`, `runtime/terminal.rs` | `ui-style-guide.md`, `terminal-input-hardening.md` |
| Scratch workspace / its policy text | `scratch.rs`, `ui/new_session/*`, `runtime/handover.rs` | §Scratch workspace above, `testing.md` |
| Release | `scripts/release.sh` | `releasing.md` |

[testing.md](./testing.md) is the authoritative verification matrix.
