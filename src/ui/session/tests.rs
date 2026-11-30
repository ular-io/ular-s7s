//! Session screen key-handling tests: table focus/navigation, keyword search,
//! profile-number filtering, resume gating, global refresh/quit from the table,
//! and owning-profile resolution.

use crate::model::Agent;
use crate::ui::effect::AppEffect;
use crate::ui::test_support::*;
use crate::ui::*;
use crossterm::event::{KeyCode, KeyModifiers};
use std::path::PathBuf;

#[test]
fn session_profile_root_resolves_owning_profile_path() {
    let mut app = app_with_session();
    app.profiles.profiles.push(crate::profile::Profile {
        id: "profile-team".to_string(),
        agent: Agent::Codex,
        name: "Team".to_string(),
        path: PathBuf::from("/tmp/codex-team"),
        oauth_token: None,
        active: true,
        shortcut: None,
        builtin: false,
    });
    app.sessions[0].profile_id = "profile-team".to_string();

    assert_eq!(
        crate::session_delete::session_profile_root(&app.profiles, &app.sessions[0]),
        Some(PathBuf::from("/tmp/codex-team"))
    );

    // Unknown profile id must resolve to None (no default-root fallback:
    // that would write title metadata into the wrong account store).
    app.sessions[0].profile_id = "ghost".to_string();
    assert_eq!(
        crate::session_delete::session_profile_root(&app.profiles, &app.sessions[0]),
        None
    );
}

#[test]
fn ctrl_u_updates_sessions_without_entering_rename_mode() {
    let mut app = empty_app();

    app.on_key_table(key(KeyCode::Char('u'), KeyModifiers::CONTROL));

    // The handler only enqueues the effect; the rescan/status run at the boundary.
    assert_eq!(app.mode, UiMode::Table);
    assert_eq!(app.pending_effect, Some(AppEffect::RefreshAll));

    // The effect prepares (in-progress status + scheduled scan); the scan runs
    // after the event loop renders the preparing frame.
    app.apply_effect();
    assert!(app.pending_effect.is_none());
    assert_eq!(
        app.status_msg.as_deref(),
        Some("updating sessions and usage…")
    );
    assert!(app.refresh_scan_scheduled());

    app.start_scheduled_refresh_scan();
    assert!(app.poll_background());
    assert!(matches!(
        app.status_msg.as_deref(),
        Some(msg) if msg.starts_with("session update complete · ")
    ));
}

#[test]
fn quit_requires_two_presses() {
    let mut app = app_with_session();

    app.on_key_table(key(KeyCode::Char('q'), KeyModifiers::NONE));
    assert!(!app.should_quit);
    assert_eq!(
        app.status_msg.as_deref(),
        Some("Press q or ctrl+c again to quit")
    );

    app.on_key_table(key(KeyCode::Char('q'), KeyModifiers::NONE));
    assert!(app.should_quit);
}

#[test]
fn quit_keys_are_ignored_during_grace_after_handover() {
    let mut app = app_with_session();
    app.begin_quit_grace();
    let initial_grace = app.quit_grace_until.unwrap();

    // During the grace period, exits do not trigger even on rapid key spam (Ctrl+C x 2), extending grace period.
    app.on_key_table(key(KeyCode::Char('c'), KeyModifiers::CONTROL));
    app.on_key_table(key(KeyCode::Char('c'), KeyModifiers::CONTROL));
    assert!(!app.quit_armed);
    assert!(!app.should_quit);
    assert!(app.quit_grace_until.unwrap() >= initial_grace);

    // Restores normal "press twice to exit" behavior after grace period expires (user halts spamming).
    app.quit_grace_until = Some(std::time::Instant::now() - std::time::Duration::from_millis(1));
    app.on_key_table(key(KeyCode::Char('c'), KeyModifiers::CONTROL));
    assert!(app.quit_armed);
    app.on_key_table(key(KeyCode::Char('c'), KeyModifiers::CONTROL));
    assert!(app.should_quit);
}

#[test]
fn tab_no_longer_toggles_focus_in_session_table() {
    let mut app = app_with_session();

    app.on_key_table(key(KeyCode::Tab, KeyModifiers::NONE));

    assert_eq!(app.focus, Focus::Table);
}

#[test]
fn arrow_keys_move_column_focus_in_session_screen() {
    let mut app = app_with_session();
    assert_eq!(app.focus, Focus::Table);

    app.on_key_table(key(KeyCode::Right, KeyModifiers::NONE));
    assert_eq!(app.focus, Focus::Preview);

    app.on_key_table(key(KeyCode::Left, KeyModifiers::NONE));
    assert_eq!(app.focus, Focus::Table);
    assert_eq!(app.screen, Screen::Session);
}

#[test]
fn dot_toggles_preview_expansion_only_when_preview_focused() {
    let mut app = app_with_session();
    assert!(!app.preview_expanded);

    // Ignored while the table is focused.
    app.on_key_table(key(KeyCode::Char('.'), KeyModifiers::NONE));
    assert!(!app.preview_expanded);

    // Toggles once the preview column is focused.
    app.on_key_table(key(KeyCode::Right, KeyModifiers::NONE));
    app.on_key_table(key(KeyCode::Char('.'), KeyModifiers::NONE));
    assert!(app.preview_expanded);
    app.on_key_table(key(KeyCode::Char('.'), KeyModifiers::NONE));
    assert!(!app.preview_expanded);
}

#[test]
fn changing_session_selection_resets_preview_expansion() {
    let mut app = app_with_session();
    app.on_key_table(key(KeyCode::Right, KeyModifiers::NONE));
    app.on_key_table(key(KeyCode::Char('.'), KeyModifiers::NONE));
    assert!(app.preview_expanded);

    // Table navigation collapses the preview again (selection may change).
    app.focus = Focus::Table;
    app.on_key_table(key(KeyCode::Down, KeyModifiers::NONE));
    assert!(!app.preview_expanded);
}

#[test]
fn right_key_on_preview_opens_detail_screen() {
    let mut app = app_with_session();

    app.on_key_table(key(KeyCode::Right, KeyModifiers::NONE)); // focus preview
    app.on_key_table(key(KeyCode::Right, KeyModifiers::NONE)); // enter details

    assert_eq!(app.screen, Screen::Detail);
    let d = app.detail.as_ref().expect("detail state");
    assert_eq!(d.focus, DetailFocus::Questions);
    assert_eq!(d.turns.len(), 1);
    assert_eq!(d.turns[0].user, "hello");
}

#[test]
fn search_tab_closes_prompt_and_focuses_preview() {
    let mut app = app_with_session();
    app.mode = UiMode::Keyword;
    app.filter.keyword = "hello".to_string();

    app.on_key_keyword(key(KeyCode::Tab, KeyModifiers::NONE));

    assert_eq!(app.mode, UiMode::Table);
    assert_eq!(app.focus, Focus::Preview);
    assert_eq!(app.filter.keyword, "hello");
}

#[test]
fn search_backtab_closes_prompt_and_focuses_table() {
    let mut app = app_with_session();
    app.mode = UiMode::Keyword;
    app.focus = Focus::Preview;
    app.filter.keyword = "hello".to_string();

    app.on_key_keyword(key(KeyCode::BackTab, KeyModifiers::SHIFT));

    assert_eq!(app.mode, UiMode::Table);
    assert_eq!(app.focus, Focus::Table);
    assert_eq!(app.filter.keyword, "hello");
}

#[test]
fn search_arrow_keys_move_cursor_and_edit_mid_string() {
    let mut app = app_with_session();
    app.mode = UiMode::Keyword;
    app.filter.keyword = "helo".to_string();
    app.keyword_cursor = app.filter.keyword.len();

    // Move cursor left twice, insert missing 'l' -> resolves to "hello".
    app.on_key_keyword(key(KeyCode::Left, KeyModifiers::NONE));
    app.on_key_keyword(key(KeyCode::Left, KeyModifiers::NONE));
    assert_eq!(app.keyword_cursor, 2);
    app.on_key_keyword(key(KeyCode::Char('l'), KeyModifiers::NONE));
    assert_eq!(app.filter.keyword, "hello");
    assert_eq!(app.keyword_cursor, 3);

    // Verify Home/End navigation and Backspace/Delete actions at current cursor positions.
    app.on_key_keyword(key(KeyCode::Home, KeyModifiers::NONE));
    assert_eq!(app.keyword_cursor, 0);
    app.on_key_keyword(key(KeyCode::Delete, KeyModifiers::NONE));
    assert_eq!(app.filter.keyword, "ello");
    app.on_key_keyword(key(KeyCode::End, KeyModifiers::NONE));
    app.on_key_keyword(key(KeyCode::Backspace, KeyModifiers::NONE));
    assert_eq!(app.filter.keyword, "ell");
    assert_eq!(app.keyword_cursor, app.filter.keyword.len());
}

#[test]
fn search_cursor_moves_over_multibyte_chars() {
    let mut app = app_with_session();
    app.mode = UiMode::Keyword;
    app.filter.keyword = "한글".to_string();
    app.keyword_cursor = app.filter.keyword.len();

    // Must traverse by character boundary step (3 bytes per Hangul char).
    app.on_key_keyword(key(KeyCode::Left, KeyModifiers::NONE));
    assert_eq!(app.keyword_cursor, "한".len());
    app.on_key_keyword(key(KeyCode::Char('x'), KeyModifiers::NONE));
    assert_eq!(app.filter.keyword, "한x글");
}

#[test]
fn number_key_filters_by_active_profile() {
    let mut app = app_with_profiles();

    // <2> key: filters only by the second active profile (profile-x).
    app.on_key_table(key(KeyCode::Char('2'), KeyModifiers::NONE));
    assert_eq!(app.filtered.len(), 1);
    assert_eq!(app.sessions[app.filtered[0]].profile_id, "profile-x");

    // <0> key: clears active filters.
    app.on_key_table(key(KeyCode::Char('0'), KeyModifiers::NONE));
    assert_eq!(app.filtered.len(), 2);
}

#[test]
fn resume_with_a_missing_folder_asks_for_another_folder() {
    let mut app = app_with_cwd("/no/such/dir/s7s-xyz");

    app.on_key_table(key(KeyCode::Enter, KeyModifiers::NONE));

    assert!(app.resume_request.is_none());
    assert_eq!(app.mode, UiMode::MissingFolder);
    assert!(app.pending_missing_folder.as_ref().unwrap().choose_focused);

    app.on_key_missing_folder(key(KeyCode::Esc, KeyModifiers::NONE));
    assert_eq!(app.mode, UiMode::Table);
    assert!(app.pending_missing_folder.is_none());
    assert!(app.change_folder.is_none());
}

#[test]
fn missing_folder_cancel_button_closes_without_the_folder_dialog() {
    let mut app = app_with_cwd("/no/such/dir/s7s-xyz");
    app.on_key_table(key(KeyCode::Enter, KeyModifiers::NONE));

    app.on_key_missing_folder(key(KeyCode::Right, KeyModifiers::NONE));
    app.on_key_missing_folder(key(KeyCode::Enter, KeyModifiers::NONE));

    assert_eq!(app.mode, UiMode::Table);
    assert!(app.change_folder.is_none());
    assert!(app.resume_request.is_none());
}

#[test]
fn missing_folder_choose_opens_change_folder_at_the_nearest_existing_folder() {
    let existing = std::env::temp_dir();
    let missing = existing.join("s7s-missing-xyz").join("project");
    let mut app = app_with_cwd(&missing.to_string_lossy());
    app.on_key_table(key(KeyCode::Enter, KeyModifiers::NONE));

    app.on_key_missing_folder(key(KeyCode::Enter, KeyModifiers::NONE));

    assert_eq!(app.mode, UiMode::ChangeFolder);
    assert_eq!(app.change_folder_target, Some(0));
    let state = app.change_folder.as_ref().expect("dialog");
    assert!(state.resume_after);
    assert_eq!(PathBuf::from(&state.input.value), existing);
    assert!(state.input.select_all);
}

#[test]
fn change_folder_from_the_palette_does_not_resume() {
    let mut app = app_with_cwd("/tmp");
    app.open_change_folder_at(0);
    assert!(!app.change_folder.as_ref().expect("dialog").resume_after);
}

#[test]
fn resume_with_a_missing_folder_is_only_an_alert_for_antigravity() {
    let mut app = app_with_cwd("/no/such/dir/s7s-xyz");
    app.sessions[0].agent = Agent::Antigravity;

    app.on_key_table(key(KeyCode::Enter, KeyModifiers::NONE));

    assert!(app.resume_request.is_none());
    assert_eq!(app.mode, UiMode::Message);
    assert!(app.message.is_some());
    assert!(app.pending_missing_folder.is_none());
}

#[test]
fn resume_allowed_when_folder_exists() {
    // Since "/tmp" exists on disk, resume request should be configured.
    let mut app = app_with_cwd("/tmp");

    app.on_key_table(key(KeyCode::Enter, KeyModifiers::NONE));

    assert_eq!(app.resume_request, Some(0));
    assert_eq!(app.mode, UiMode::Table);
}
