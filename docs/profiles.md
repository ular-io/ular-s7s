# Profiles (Multiple Subscriptions)

> Status: Current
> Read when: Changing profiles, config roots, login, or agent environment injection.
> Entry points: `src/profile.rs`, `src/ui/profile/`, `src/resume.rs`

Profile = a bundle of **Agent type + Name + config folder (path) + OAuth token (storage only)**.
Even for the same agent, if the config folder is different, it is a separate profile (e.g., Claude personal subscription + team subscription). Implementation is in `src/profile.rs` (model/storage) and `src/ui/profile/` (profile screen/form: `state`, `input`, `render`). Usage/model fetch coordination lives in `src/ui/probes.rs`, the cross-feature helpers `set_single_profile` and `profile_name` in `src/ui/screen.rs`, and `session_profile_root` in `src/session_delete.rs`.

## Storage Location

- `~/.config/s7s/profiles.json` (`config_base_dir()`, `src/config.rs` — hardcoded, all platforms)
- This is a file owned and saved by the app (the configuration `config.toml` is manually edited by the user and is separate from profiles).
- Since the OAuth token can be included in plain text, it is given **0600 permissions** when saved: the file is written as a `0600` temp file and renamed over the store (`store_lock::replace_file`), so a concurrent reader never sees a partial file.
- Several running s7s instances share the file. TUI edits are saved as a `ProfileChange` (`Upsert`, `Remove`, `Shortcuts`) applied by id onto a freshly read file under `store_lock::with_store_lock` (`ProfileStore::commit`), so one instance never drops profiles another saved. `Shortcuts` writes this instance's header order; numbered profiles it has never loaded keep a shortcut after that order while slots remain. A file that cannot be parsed is not overwritten (the save fails with `failed to save profiles.json`).
- The in-memory list is read at startup and on `ctrl+u` (`App::reload_shared_stores`, which keeps the selected profile by id and drops profile filters for removed profiles). There is no file watching. Startup still falls back to the builtins for an unreadable file; `ctrl+u` instead keeps the in-memory list and shows `Reload Failed`.
- It seeds the default 3 (builtin) on first run. Builtin profiles cannot be deleted or have their agents changed, and even if they are manually edited out, they are re-seeded upon load.

## Meaning of the Path

Profile path = Agent **config root**. The session directory is obtained by derivation rules.

| Agent | Default Root | Session Directory |
| :-- | :-- | :-- |
| Claude | `~/.claude` | `<path>/projects` |
| Codex | `~/.codex` | `<path>/sessions` |
| Antigravity | `~/.gemini/antigravity-cli` | `<path>` itself |

Built-in profiles are seeded at these default roots. `config.toml` does not affect
this: the legacy directory keys were removed and `seed_builtin()` hardcodes
`default_root()`.

## Agent Type Lock

The agent type is chosen once, while creating the profile. In the Edit Profile form
the Agent row is dim, is skipped by focus rotation, and does not respond to
`←`/`→`/`space`; the notice line reads `Agent type is fixed — delete and re-add to
change it`. Only Name and Config Path stay editable.

`(agent, path)` is the profile's real identity — it is the key both
`duplicate_exists()` and the `load_from()` dedup use, and derived-session commands
carry `--profile <source ID>` as plain text. If the pair behind an id could change,
an already emitted command would silently resolve to a different account. The path
half is still editable; locking it too is a separate, undecided change.

`ProfileFormState::locked()` derives the lock from `editing_id` rather than storing a
separate value, so the two can never disagree, and `App::form_agent()` reads the agent
from the stored profile while editing — a drifting radio index cannot reach the store.
Locking Config Path later means widening what `locked()` gates, not adding a second
lock value.

## Env Injection Rules (Core Precautions)

During usage query, resume/new session execution, and Claude rename CLI attempts (`claude --resume <id> --name ...`), the profile path is injected as an environment variable:

| Agent | Environment Variable | Notes |
| :-- | :-- | :-- |
| Claude | `CLAUDE_CONFIG_DIR` | |
| Codex | `CODEX_HOME` | |
| Antigravity | None | Additional profiles skip usage, and resume executes with the default account |

It has been empirically confirmed that Antigravity does not have a dedicated variable (2026-07-14, agy 1.1.2 — exhaustive strings check on the binary + boot experiment specifying `ANTIGRAVITY_CONFIG_DIR`, "agy env injection verification" section in [Model Selection](models.md)). Accordingly, **Antigravity is dim and unselectable in the Add Profile form** — the creation of an additional profile with no functionality is blocked outright. Existing Antigravity profiles stay editable but keep their agent type (see [Agent Type Lock](#agent-type-lock)).

**It is not injected for the default path profile** (`Profile::env_var()` returns None). Usage/model probes still remove an inherited `CLAUDE_CONFIG_DIR`/`CODEX_HOME` for every profile, so a default-path probe never reads another profile's account ([usage-display.md](usage-display.md)); resume/new-session launches do not remove them.
Reasons confirmed empirically:

- The core state file `.claude.json` of Claude Code (onboarding/account/folder trust) is located at **`~/.claude.json` (home root)** when the env is not set, and at **`<dir>/.claude.json`** when `CLAUDE_CONFIG_DIR` is set.
- Therefore, `CLAUDE_CONFIG_DIR=~/.claude claude` is **not the same** as `claude` — if `~/.claude/.claude.json` does not exist, it is recognized as a new installation and starts over from theme selection/login.
- Keychain authentication items are also separated based on the config path.

### Contaminated Env Cleanup (Guaranteeing Transcript Save)

Claude Code sessions inject `CLAUDECODE=1`, `CLAUDE_CODE_SESSION_ID`, `CLAUDE_CODE_CHILD_SESSION=1`, etc. into child processes. If s7s is executed inside a claude session (`!`/Bash), it inherits these variables, and the claude launched by s7s (confirmed empirically in 2.1.204+) sees `CLAUDE_CODE_CHILD_SESSION=1`, considers itself a child session for automation, and **completely skips saving the transcript** — the session appears to have disappeared from both the s7s list and `/resume` (it actually just didn't save, unrecoverable).

When the enclosing Claude Code session runs as a job, it also carries `CLAUDE_JOB_DIR`. An interactive claude inheriting it takes that job's name and writes it into the session it opens (`ai-title` and `agent-name` records), so a session resumed from s7s shows the outer session's title instead of its own (verified on 2.1.336; `claude -p` did not write them).

To prevent both, `src/resume.rs::sanitize_agent_env()` removes these variables from the process env and injects `CLAUDE_CODE_FORCE_SESSION_PERSISTENCE=1` when spawning a resume/new session. Unlike profile envs (like `CLAUDE_CONFIG_DIR`), it is processed as process env rather than as a command string prefix — to ensure shell initialization does not reset these variables and to avoid cluttering the preview string.

## Additional Profile Initial Setup

Since the new config folder is empty of onboarding/login state, you must manually run it once to complete it:

```bash
CLAUDE_CONFIG_DIR=~/.claude-team claude
# → Theme selection → Login → Exit
```

### When Saving a Non-Existent Config Folder (Automating Creation + Login)

If you save a non-existent path in the add/edit profile form, a confirmation modal (`Create Config Folder`, `UiMode::ProfileDirConfirm`) that automates the above initial setup appears:

- **Create** (Default focus): Creates the folder with `create_dir_all` → saves the profile → the main loop releases the TUI and executes the agent for login (`resume::run_login`). After the agent exits, it returns to the TUI, rescans sessions, and performs an incremental usage query for that profile.
- **Cancel/esc**: Returns to the form maintaining input (path can be modified).
- Login execution, unlike resume/new session, runs **in the current folder of s7s without cd**, appending only the env prefix to the **base command without flags** (`claude`/`codex`/`agy`) — usage and model queries run in the dedicated probe folder instead, whose trust s7s records in the profile's config itself ([usage-display.md](./usage-display.md)).
- For **Antigravity additional paths**, env injection is impossible, making login execution meaningless, so it only creates the folder + saves and displays an informational message (`profile::login_runnable()` check).

- **Trust is on a per-folder basis** and is saved in `projects.<path>.hasTrustDialogAccepted` of `<dir>/.claude.json`. It is not shared between profiles, so in a new profile, it asks once for each folder for the first time.
- Usage and model queries spawn the CLI in `~/.config/s7s/probe`, and s7s adds that folder's trust record to the profile's config (`<dir>/.claude.json`, `<CODEX_HOME>/config.toml`) before the first query, so no manual trust is needed for them ([usage-display.md](./usage-display.md)).

## Session / Filter / Usage Integration

- The New Session dialog is shared across the query/detail/profile screens and is opened with `ctrl+n` (the existing `enter` to open from the profile screen is replaced by `ctrl+n`). The dialog consists of 3 dropdown controls and an OK/Cancel button row at the bottom (OK left, Cancel right):
  **Profile Combobox** (text input disabled, usage displayed next to each name),
  **Model Combobox** (text input disabled — for items, initial selection, and OK disable rules, see [Model Selection](models.md)),
  **Folder Combobox** (text input allowed).
  Focus cycles through Profile → Model → Folder → OK → Cancel using `tab`/`shift+tab` (buttons are independent tab stops; movement between buttons is also possible with `←`/`→`).
  Button and focus styling follows [ui-style-guide.md](./ui-style-guide.md); this
  document owns interaction and profile semantics only.
  - Default profile: The query/detail screen uses the selected session's profile; the profile screen uses the selected profile.
  - Initial folder value & focus: The query/detail screen starts with the selected session's folder filled and focus on Profile; the profile screen starts with the folder empty and focus on Folder, with the Folder dropdown open (first item highlighted).
  - `enter` is the default action of the focused control: Buttons perform their function (OK = start session, Cancel = cancel); if a dropdown is closed, it opens the list; if open, it commits the cursor item and closes (if the cursor is not on the list, it commits the input text as is). The global `enter` = OK (start session) shortcut has been removed — to start a session, focus on the OK button and press `enter`.
  - `→` (closed dropdown) also opens the list. Profile/Model (uneditable) opens with the cursor on the current selection, and Folder puts the cursor on the first item.
  - `↑`/`↓` rotates vertical focus between controls when the dropdown is closed (Profile ↔ Model ↔ Folder ↔ Buttons, wraps at both ends like `tab` — the button row is a single vertical stop and entering it focuses OK first); when open, it moves the list cursor. Open lists wrap around top-to-bottom — `↑` at the top moves to the bottom (without closing), and `↓` at the bottom moves to the top.
  - Dropdown Common (when open): `space` only selects and keeps the list open (folder immediately reflects in the input box); `esc` closes without selecting. `tab`/`shift+tab` commits the cursor item, then closes and moves focus (commit-then-move — closing without selecting is exclusive to `esc`).
  - Folder Combo: Typing automatically opens the dropdown (can also be opened with `enter`/`→`), displaying matching folders at the top (normal color) and non-matching folders at the bottom (soft dim color like the "left" label) (no hiding); each group is ordered by latest session activity (`ui::cwds_by_latest`). Every row, `[SCRATCH]` included, ends with the folder's total session count as a dim ` (N)` (`NewSessionState::folder_counts`). `→` while open only moves the text cursor right (the select+close complete function is removed — press `space` to reflect the cursor folder in the input box, or `enter` to reflect + close).
  - Starting a session is done via OK button `enter` (if the folder is empty, a "Select a folder first" error is shown on the left of the button row), cancel via Cancel button/`esc`. After execution, it returns to the session screen and rescans to reflect the newly saved session.
- Scanning is performed per profile loop, assigning a `profile_id` to each session (cached values are not trusted and always reassigned on scan — prevents stale data when deleting/recreating profiles).
- The meta paths used by rename (`rename.rs`) and Antigravity meta cleanup on
  session deletion derive from `session.profile_id → Profile.path`. If the
  affiliated profile is missing, do not fall back to the default path: rename
  aborts, while deletion skips agy metadata cleanup after deleting the body.
- Profiles without numbers are also scanned (the spec is to display all in the session list). The header displays up to 5 profiles as `<1>`~`<5>`, filtering them using the same number keys in the session screen.
- Rows 1~3 in the profile table are fixed to the default `Claude` → `Codex` → `Antigravity` order. User-added profiles are displayed from row 4 in registration order.
- In the profile screen, pressing `1`~`5` inserts the selected profile at that number position. Subsequent numbers shift down by one, and if 5 are already assigned, the existing number 5 is unassigned. `space` toggles the number. If assigned, the profile loses its number, shifts following numbers up, and unassigned profiles are appended after the current last number. Attempting to add when all 5 are assigned displays an error dialog and leaves the state unchanged. Number order is managed by a separate `shortcut` field, while profile table rows are fixed to registration order regardless of number changes.
- Deleting a profile removes it from the list, filters, usage state, and session list, but keeps the actual folder.
- In the agent filter (`a`) and folder filter (`f`) dialogs, checking an item (`space`) immediately reflects the selection in `filter` and calls `recompute()`, updating the background session list in real-time without closing the dialog (`sync_agent_selection_to_filter` / `sync_folder_selection_to_filter`). Enter = confirm and close, Esc = close (selection already reflected).
- When the folder filter opens, folders already selected in `filter` appear first; selected and unselected groups are each ordered by latest session activity (newest first, ties by name; `ui::by_latest_activity`, shared by every folder list). Each row ends with a dim ` (N)`: the sessions that every active condition except the folder filter keeps (keyword, agent, profile, bookmark, open workspace), i.e. what selecting that folder alone would list; folders with no match stay listed as `(0)` (`App::folder_counts`). This order and the counts are captured at open time and stay stable while the dialog is open, including across live selection changes and search queries. Reopening captures the latest selection state and creates a new order.
- Usage query target: Profiles with an existing path (only the default path for Antigravity). Even during refresh, the previous successful value (`UsageEntry.last`) is maintained in gray.
- Upon saving profile add/edit, all sessions are rescanned (cheap with mtime cache), but usage is **incrementally queried only for the saved profile**. Details: "Operation Method" section in [Usage Display](usage-display.md).

## Separating Source/Target Profiles (New Session with Context)

In a new session with context attached ([Details](session-context.md)), the profile's role is split in two.

- **Target Profile**: The profile selected in the New Session dialog. Determines the account, model, and env injection (`CLAUDE_CONFIG_DIR`/`CODEX_HOME`) of the executing agent — exactly identical to a regular new session.
- **Source Profile**: The affiliated profile of the referenced past session. It is **not injected into the target agent as env**, but only moves within the generated `s7s session ... --profile <source ID>` command. A child s7s process executing that command inside the new session independently scans all profiles to interpret the correct source.
- If the source profile has been deleted, execution aborts at the time of OK (fallback to other profiles prohibited — same account safety principle as rename). Interpretation by `s7s session` also ends in error if the requested profile is missing.
