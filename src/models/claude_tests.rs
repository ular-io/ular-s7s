use super::claude::*;
use crate::probe::pty::CAPTURE_SEPARATOR;

/// Captured vt100 output of claude 2.1.220 `/model` screen from 2026-07-28.
/// Since 2.1.220 the long-context row is named `Opus (1M context)` instead of `Opus`.
const CLAUDE_MODEL_SCREEN: &str = "\
uu
 ▐▛███▜▌   Claude Code v2.1.220
▝▜█████▛▘  Fable 5 · Claude Team
  ▘▘ ▝▝    ~/projects/my-app

   Select model
   Switch between Claude models. Your pick becomes the default for new sessions. For other/previous model names, specify with --model.

     1. Default (recommended)  Sonnet 5 · Efficient for routine tasks
     2. Sonnet                 Sonnet 5 · Efficient for routine tasks
   ❯ 3. Fable ✔                Fable 5 · Most capable for your hardest and longest-running tasks
     4. Opus (1M context)      Opus 5 with 1M context · Best for everyday, complex tasks
     5. Haiku                  Haiku 4.5 · Fastest for quick answers

   ● High effort (default) ←/→ to adjust

   Enter to set as default · s to use this session only · Esc to cancel
";

#[test]
fn parse_claude_model_screen_extracts_aliases_and_default() {
    let (models, default_model) = parse_claude_model_screen(CLAUDE_MODEL_SCREEN).unwrap();
    let values: Vec<&str> = models.iter().map(|m| m.value.as_str()).collect();
    // Excludes "Default (recommended)" row; the long-context row becomes the `[1m]` alias
    // rather than its lowercased display name.
    assert_eq!(values, ["sonnet", "fable", "opus[1m]", "haiku"]);
    assert_eq!(default_model.as_deref(), Some("fable"));
    let fable = models.iter().find(|m| m.value == "fable").unwrap();
    assert_eq!(fable.label, "Fable");
    assert!(fable.note.starts_with("Fable 5"));
    // The label keeps the screen wording even though the value is normalized.
    let opus = models.iter().find(|m| m.value == "opus[1m]").unwrap();
    assert_eq!(opus.label, "Opus (1M context)");
}

#[test]
fn claude_model_value_handles_pinned_versions_and_legacy_aliases() {
    assert_eq!(claude_model_value("Opus").as_deref(), Some("opus"));
    assert_eq!(
        claude_model_value("Opus (1M context)").as_deref(),
        Some("opus[1m]")
    );
    assert_eq!(
        claude_model_value("claude-fable-5").as_deref(),
        Some("claude-fable-5")
    );
    assert_eq!(
        claude_model_value("Opus 4.8").as_deref(),
        Some("claude-opus-4-8")
    );
    // A version the code has never seen still maps by the ID rule.
    assert_eq!(
        claude_model_value("Sonnet 6").as_deref(),
        Some("claude-sonnet-6")
    );
    // Unknown families and qualifiers are not guessed.
    assert_eq!(claude_model_value("Mythos 5"), None);
    assert_eq!(claude_model_value("Opus 5."), None);
    assert_eq!(claude_model_value("Opus (Preview)"), None);
    assert_eq!(claude_model_value("(1M context)"), None);
}

#[test]
fn parse_claude_2_1_283_versioned_picker_rows() {
    let screen = "\
  Select model

    1.  Default (recommended)  Opus 5.5 · Best for everyday, complex tasks
  ❯ 2.  Opus 5.5 ✔             Most capable for ambitious work
    3.  Fable 5.1              For your toughest challenges
    4.  Sonnet 5               Most efficient for everyday tasks
    5.  Haiku 4.5              Fastest for quick answers
    6.  Opus 5                 Best for everyday, complex tasks
    7.  Fable 5                Most capable for your hardest and longest-running tasks
    8.  Opus 4.8               Best for everyday, complex tasks
    9.  Opus 4.7               Best for everyday, complex tasks
   10.  Opus 4.6               Best for everyday, complex tasks
    11. Sonnet 4.6             Most efficient for everyday tasks
";
    let (models, default_model) = parse_claude_model_screen(screen).unwrap();
    let values: Vec<&str> = models.iter().map(|m| m.value.as_str()).collect();
    assert_eq!(
        values,
        [
            "claude-opus-5-5",
            "claude-fable-5-1",
            "claude-sonnet-5",
            "claude-haiku-4-5-20251001",
            "claude-opus-5",
            "claude-fable-5",
            "claude-opus-4-8",
            "claude-opus-4-7",
            "claude-opus-4-6",
            "claude-sonnet-4-6",
        ]
    );
    assert_eq!(default_model.as_deref(), Some("claude-opus-5-5"));
}

#[test]
fn parse_claude_2_1_284_picker_with_rows_below_the_fold() {
    // 2.1.284 added `Sonnet 5.5`; twelve rows need two captures to see them all.
    let first = "\
  Select model

    1.  Default (recommended)  Opus 5.5 · Best for everyday, complex tasks
  ❯ 2.  Opus 5.5 ✔             For complex work and everyday tasks
    3.  Fable 5.1              For your toughest challenges
    4.  Sonnet 5.5             Most efficient for simpler tasks
    5.  Haiku 4.5              Fastest for quick answers
    6.  Sonnet 5               Efficient for routine tasks
    7.  Opus 5                 Best for everyday, complex tasks
    8.  Fable 5                Most capable for your hardest and longest-running tasks
    9.  Opus 4.8               Best for everyday, complex tasks
  ↓ 10. Opus 4.7               Best for everyday, complex tasks
     … +2 models
";
    let last = "\
  Select model

  ↑ 3.  Fable 5.1              For your toughest challenges
    4.  Sonnet 5.5             Most efficient for simpler tasks
    5.  Haiku 4.5              Fastest for quick answers
    6.  Sonnet 5               Efficient for routine tasks
    7.  Opus 5                 Best for everyday, complex tasks
    8.  Fable 5                Most capable for your hardest and longest-running tasks
    9.  Opus 4.8               Best for everyday, complex tasks
    10. Opus 4.7               Best for everyday, complex tasks
    11. Opus 4.6               Best for everyday, complex tasks
  ❯ 12. Sonnet 4.6             Efficient for routine tasks
";
    let complete = format!("{first}{CAPTURE_SEPARATOR}{last}");
    assert!(!claude_picker_has_more_rows(first, &complete));
    let (models, default_model) = parse_claude_model_screen(&complete).unwrap();
    let values: Vec<&str> = models.iter().map(|m| m.value.as_str()).collect();
    assert_eq!(
        values,
        [
            "claude-opus-5-5",
            "claude-fable-5-1",
            "claude-sonnet-5-5",
            "claude-haiku-4-5-20251001",
            "claude-sonnet-5",
            "claude-opus-5",
            "claude-fable-5",
            "claude-opus-4-8",
            "claude-opus-4-7",
            "claude-opus-4-6",
            "claude-sonnet-4-6",
        ]
    );
    assert_eq!(default_model.as_deref(), Some("claude-opus-5-5"));
}

#[test]
fn parse_claude_2_1_312_picker_with_haiku_5_5() {
    // 2.1.312 added `Haiku 5.5`; without its ID the whole list failed to parse.
    let first = "\
  Select model

    1.  Default (recommended)  Opus 5.5 · Best for everyday, complex tasks
    2.  Opus 5.5               For complex work and everyday tasks
    3.  Fable 5.1              For your toughest challenges
  ❯ 4.  Sonnet 5.5 ✔           Most efficient for simpler tasks
    5.  Haiku 5.5              Fastest for quick answers
    6.  Haiku 4.5              Fastest for quick answers
    7.  Sonnet 5               Efficient for routine tasks
    8.  Opus 5                 Best for everyday, complex tasks
    9.  Fable 5                Most capable for your hardest and longest-running tasks
  ↓ 10. Opus 4.8               Best for everyday, complex tasks
     … +3 models
";
    let last = "\
  Select model

  ↑ 4.  Sonnet 5.5 ✔           Most efficient for simpler tasks
    5.  Haiku 5.5              Fastest for quick answers
    6.  Haiku 4.5              Fastest for quick answers
    7.  Sonnet 5               Efficient for routine tasks
    8.  Opus 5                 Best for everyday, complex tasks
    9.  Fable 5                Most capable for your hardest and longest-running tasks
    10. Opus 4.8               Best for everyday, complex tasks
    11. Opus 4.7               Best for everyday, complex tasks
    12. Opus 4.6               Best for everyday, complex tasks
  ❯ 13. Sonnet 4.6             Efficient for routine tasks
";
    let complete = format!("{first}{CAPTURE_SEPARATOR}{last}");
    assert!(!claude_picker_has_more_rows(first, &complete));
    let (models, default_model) = parse_claude_model_screen(&complete).unwrap();
    let values: Vec<&str> = models.iter().map(|m| m.value.as_str()).collect();
    assert_eq!(
        values,
        [
            "claude-opus-5-5",
            "claude-fable-5-1",
            "claude-sonnet-5-5",
            "claude-haiku-5-5",
            "claude-haiku-4-5-20251001",
            "claude-sonnet-5",
            "claude-opus-5",
            "claude-fable-5",
            "claude-opus-4-8",
            "claude-opus-4-7",
            "claude-opus-4-6",
            "claude-sonnet-4-6",
        ]
    );
    assert_eq!(default_model.as_deref(), Some("claude-sonnet-5-5"));
}

#[test]
fn parse_claude_2_1_358_picker_with_5_6_models() {
    let screen = "\
  Select model

    1.  Default (recommended)  Opus 5.6 · For complex work and everyday tasks
    2.  Opus 5.6               For complex work and everyday tasks
    3.  Fable 5.2              For your toughest challenges
  ❯ 4.  Sonnet 5.6 ✔           Most efficient for simpler tasks
    5.  Haiku 5.5              Fastest for quick answers
";
    let (models, default_model) = parse_claude_model_screen(screen).unwrap();
    let values: Vec<&str> = models.iter().map(|m| m.value.as_str()).collect();
    assert_eq!(
        values,
        [
            "claude-opus-5-6",
            "claude-fable-5-2",
            "claude-sonnet-5-6",
            "claude-haiku-5-5"
        ]
    );
    assert_eq!(default_model.as_deref(), Some("claude-sonnet-5-6"));
}

#[test]
fn claude_picker_rejects_incomplete_or_unknown_catalogs() {
    let first = "\
  Select model
    1. Default (recommended)  Opus 5.5
  ❯ 2. Opus 5.5 ✔             Most capable
    3. Sonnet 5               Efficient
     … +1 model
";
    assert!(claude_picker_has_more_rows(first, first));
    assert!(parse_claude_model_screen(first).is_none());

    let last = "\
  Select model
    1. Default (recommended)  Opus 5.5
    2. Opus 5.5 ✔             Most capable
    3. Sonnet 5               Efficient
  ↓ 4. Haiku 4.5              Fastest
     … +1 model
";
    let complete = format!("{first}{CAPTURE_SEPARATOR}{last}");
    assert!(!claude_picker_has_more_rows(first, &complete));
    assert_eq!(parse_claude_model_screen(&complete).unwrap().0.len(), 3);

    let unknown = first
        .replace("Sonnet 5", "Mythos 5")
        .replace("     … +1 model", "");
    assert!(parse_claude_model_screen(&unknown).is_none());
}

#[test]
fn parse_claude_model_screen_drops_rows_without_a_usable_alias() {
    // A custom model whose name is not an alias must not become a selectable entry, and
    // must not become default_model even when ✔ sits on it.
    let screen = "\
   Select model

     1. Default (recommended)  Sonnet 5 · Efficient for routine tasks
     2. Sonnet                 Sonnet 5 · Efficient for routine tasks
   ❯ 3. opus (turbo mode) ✔    Custom model
";
    let (models, default_model) = parse_claude_model_screen(screen).unwrap();
    let values: Vec<&str> = models.iter().map(|m| m.value.as_str()).collect();
    assert_eq!(values, ["sonnet"]);
    assert_eq!(default_model, None);
}

#[test]
fn parse_claude_model_screen_folds_duplicate_alias_rows() {
    // Real 2.1.220 state after a stale `--model 'opus (1m context)'` launch: the CLI shows
    // the bogus value as an extra "Custom model" row that normalizes to the same alias.
    let screen = "\
   Select model

     1. Default (recommended)  Sonnet 5 · Efficient for routine tasks
     2. Opus (1M context)      Opus 5 with 1M context · Best for everyday, complex tasks
   ❯ 3. opus (1m context) ✔    Custom model
";
    let (models, default_model) = parse_claude_model_screen(screen).unwrap();
    assert_eq!(models.len(), 1);
    assert_eq!(models[0].value, "opus[1m]");
    assert_eq!(models[0].label, "Opus (1M context)");
    assert_eq!(default_model.as_deref(), Some("opus[1m]"));
}

#[test]
fn parse_claude_model_screen_default_row_checked_means_cli_default() {
    // If ✔ is on the Default row, default_model is None (relying on CLI Default).
    let screen = "\
   Select model

   ❯ 1. Default (recommended) ✔  Opus 4.8 · Best for everyday tasks
     2. Sonnet                   Sonnet 5 · Efficient for routine tasks
";
    let (models, default_model) = parse_claude_model_screen(screen).unwrap();
    assert_eq!(models.len(), 1);
    assert_eq!(models[0].value, "sonnet");
    assert_eq!(default_model, None);
}

#[test]
fn parse_claude_model_screen_requires_header() {
    // Numbered lines before "Select model" header (e.g. boot banners) are ignored.
    assert!(parse_claude_model_screen("  1. Fable  Fable 5\n").is_none());
}

/// claude 2.1.328 folds older models into `▸ More models`. Screens captured on 2026-11-19.
const PICKER_2_1_328_COLLAPSED: &str = "\
  Select model
  Your pick is the default for new sessions. For other models, use --model.
    1.  Default (recommended)  Opus 5.5 · Best for everyday, complex tasks
  ❯ 2.  Opus 5.5 ✔             For complex work and everyday tasks
    3.  Fable 5.2              For your toughest challenges
    4.  Sonnet 5.5             Most efficient for simpler tasks
    5.  Haiku 5.5              Fastest for quick answers
    ▸   More models
  ● High effort ←/→ to adjust
  s to use this session only · Enter to save · Esc to cancel
";

const PICKER_2_1_328_ON_GROUP: &str = "\
  Select model
    1.  Default (recommended)  Opus 5.5 · Best for everyday, complex tasks
    2.  Opus 5.5 ✔             For complex work and everyday tasks
    3.  Fable 5.2              For your toughest challenges
    4.  Sonnet 5.5             Most efficient for simpler tasks
    5.  Haiku 5.5              Fastest for quick answers
  ❯ ▸   More models
  Enter to expand · Esc to cancel
";

fn picker_2_1_328_expanded(caret: usize) -> String {
    let rows = [
        "Default (recommended)  Opus 5.5 · Best for everyday, complex tasks",
        "Opus 5.5 ✔             For complex work and everyday tasks",
        "Fable 5.2              For your toughest challenges",
        "Sonnet 5.5             Most efficient for simpler tasks",
        "Haiku 5.5              Fastest for quick answers",
        "Fable 5.1              Most capable for your hardest and longest-running tasks",
        "Haiku 4.5              Fastest for quick answers",
        "Sonnet 5               Efficient for routine tasks",
        "Opus 5                 Best for everyday, complex tasks",
        "Fable 5                Most capable for your hardest and longest-running tasks",
        "Opus 4.8               Best for everyday, complex tasks",
        "Opus 4.7               Best for everyday, complex tasks",
        "Opus 4.6               Best for everyday, complex tasks",
        "Sonnet 4.6             Efficient for routine tasks",
    ];
    let mut screen = String::from("  Select model\n");
    for (i, row) in rows.iter().enumerate() {
        let n = i + 1;
        let mark = if n == caret { "❯" } else { " " };
        screen.push_str(&format!("  {mark} {:<4}{row}\n", format!("{n}.")));
        if n == 5 {
            let mark = if caret == 0 { "❯" } else { " " };
            screen.push_str(&format!("  {mark} ▾   More models\n"));
        }
    }
    screen
}

fn joined(screens: &[&str]) -> String {
    screens.join(CAPTURE_SEPARATOR)
}

#[test]
fn claude_2_1_328_step_expands_only_the_focused_group() {
    use crate::probe::pty::CaptureKey;
    let first = PICKER_2_1_328_COLLAPSED;
    // Caret on a model row: Enter would save that model as the default, so only move down.
    assert_eq!(claude_picker_step(first, first), CaptureKey::Down);
    let on_group = joined(&[first, PICKER_2_1_328_ON_GROUP]);
    assert_eq!(claude_picker_step(first, &on_group), CaptureKey::Enter);
    let header = picker_2_1_328_expanded(0);
    let opened = joined(&[first, PICKER_2_1_328_ON_GROUP, &header]);
    assert_eq!(claude_picker_step(first, &opened), CaptureKey::Down);
    let (r13, r14) = (picker_2_1_328_expanded(13), picker_2_1_328_expanded(14));
    assert_eq!(
        claude_picker_step(first, &joined(&[first, &r13, &r14])),
        CaptureKey::Down
    );
    // The caret wraps to row 1 or stays on the last row at the end of the list.
    let wrapped = picker_2_1_328_expanded(1);
    assert_eq!(
        claude_picker_step(first, &joined(&[first, &r14, &wrapped])),
        CaptureKey::Stop
    );
    assert_eq!(
        claude_picker_step(first, &joined(&[first, &r14, &r14])),
        CaptureKey::Stop
    );
}

#[test]
fn parse_claude_2_1_328_picker_with_more_models_group() {
    let first = PICKER_2_1_328_COLLAPSED;
    let (header, last) = (picker_2_1_328_expanded(0), picker_2_1_328_expanded(14));
    let complete = joined(&[first, PICKER_2_1_328_ON_GROUP, &header, &last]);
    let (models, default_model) = parse_claude_model_screen(&complete).unwrap();
    let values: Vec<&str> = models.iter().map(|m| m.value.as_str()).collect();
    assert_eq!(
        values,
        [
            "claude-opus-5-5",
            "claude-fable-5-2",
            "claude-sonnet-5-5",
            "claude-haiku-5-5",
            "claude-fable-5-1",
            "claude-haiku-4-5-20251001",
            "claude-sonnet-5",
            "claude-opus-5",
            "claude-fable-5",
            "claude-opus-4-8",
            "claude-opus-4-7",
            "claude-opus-4-6",
            "claude-sonnet-4-6",
        ]
    );
    assert_eq!(default_model.as_deref(), Some("claude-opus-5-5"));
}

#[test]
fn claude_2_1_328_picker_rejects_a_collapsed_or_gapped_capture() {
    // The group was never expanded: the older models are missing.
    assert!(parse_claude_model_screen(PICKER_2_1_328_COLLAPSED).is_none());
    // Row 7 never rendered.
    let gapped = picker_2_1_328_expanded(14).replace("    7.  Haiku 4.5", "");
    assert!(parse_claude_model_screen(&gapped).is_none());
}
