//! Choose Folder / Cancel question for a resume whose folder is gone.
//!
//! `App::request_resume` opens it for Claude and Codex sessions, whose working
//! directory follows the launch folder. Choose Folder hands over to the
//! `Change Folder` dialog (`change_folder::open_change_folder_for_resume`), and
//! saving there resumes the session. Antigravity keeps the plain error alert:
//! its resumed conversation runs only in the folder it was created in. See
//! [session-folder.md](../../../docs/session-folder.md).

use crate::ui::components::modal::{button_styles, modal_block, render_modal};
use crate::ui::components::text::{truncate_w, wrap_w};
use crate::ui::render::{centered_fixed_rect, display_path};
use crate::ui::{App, UiMode};
use ratatui::{
    layout::{Alignment, Constraint, Direction, Layout},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Padding, Paragraph},
    Frame,
};
use unicode_width::UnicodeWidthStr;

// ---- State ----

/// Session waiting for the Choose Folder/Cancel answer.
pub struct PendingMissingFolder {
    pub idx: usize,
    pub choose_focused: bool,
}

// ---- Input ----

impl App {
    pub(crate) fn open_missing_folder_prompt(&mut self, idx: usize) {
        self.pending_missing_folder = Some(PendingMissingFolder {
            idx,
            // Choosing only opens another dialog, which has its own Cancel.
            choose_focused: true,
        });
        self.mode = UiMode::MissingFolder;
        self.status_msg = None;
    }

    pub fn on_key_missing_folder(&mut self, key: crossterm::event::KeyEvent) {
        use crossterm::event::KeyCode;
        let Some(pending) = self.pending_missing_folder.as_mut() else {
            self.mode = UiMode::Table;
            return;
        };
        match key.code {
            KeyCode::Tab
            | KeyCode::BackTab
            | KeyCode::Left
            | KeyCode::Right
            | KeyCode::Char('h')
            | KeyCode::Char('l') => pending.choose_focused = !pending.choose_focused,
            KeyCode::Enter => {
                let (idx, choose) = (pending.idx, pending.choose_focused);
                self.pending_missing_folder = None;
                self.mode = UiMode::Table;
                if choose {
                    self.open_change_folder_for_resume(idx);
                }
            }
            KeyCode::Esc => {
                self.pending_missing_folder = None;
                self.mode = UiMode::Table;
            }
            _ => {}
        }
    }
}

// ---- Render ----

pub(crate) fn draw_missing_folder_prompt(f: &mut Frame, app: &App) {
    let th = &app.theme;
    let Some(pending) = &app.pending_missing_folder else {
        return;
    };
    let Some(session) = app.sessions.get(pending.idx) else {
        return;
    };
    let agent = session.agent.label().to_string();

    let full = f.area();
    let width = 76.min(full.width);
    // Borders (2) + horizontal padding (2).
    let inner_w = (width as usize).saturating_sub(4);
    let prefix_w = 1 + agent.width() + 2; // "[" + agent + "] "

    let mut content = vec![
        Line::from(vec![
            Span::styled("[", Style::default().fg(th.dim)),
            Span::styled(
                agent,
                Style::default().fg(th.warning).add_modifier(Modifier::BOLD),
            ),
            Span::styled("] ", Style::default().fg(th.dim)),
            Span::raw(truncate_w(
                &session.title(),
                inner_w.saturating_sub(prefix_w),
            )),
        ]),
        Line::from(""),
        Line::from("The project folder no longer exists:"),
    ];
    // Wrapped, not truncated: the last path component is the part that matters.
    content.extend(
        wrap_w(&display_path(&session.cwd), inner_w)
            .into_iter()
            .map(|row| {
                Line::from(Span::styled(
                    row,
                    Style::default().fg(th.warning).add_modifier(Modifier::BOLD),
                ))
            }),
    );
    content.push(Line::from(""));
    content.extend(
        wrap_w(
            "Choose Folder saves another folder for this session and resumes there.",
            inner_w,
        )
        .into_iter()
        .map(|row| Line::from(Span::styled(row, th.soft_dim()))),
    );

    // Borders (2) + top padding (1) + content + spacer (1) + buttons (1).
    let height = (content.len() as u16).saturating_add(5).min(full.height);
    let area = centered_fixed_rect(width, height, full);
    let block = modal_block(" Folder Not Found ", th.warning).padding(Padding::new(1, 1, 1, 0));
    let inner = render_modal(f, area, block, th);
    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Min(0),
            Constraint::Length(1),
            Constraint::Length(1),
        ])
        .split(inner);
    f.render_widget(Paragraph::new(content), rows[0]);

    let (focused_style, unfocused) = button_styles(th);
    let (choose_style, cancel_style) = if pending.choose_focused {
        (focused_style, unfocused)
    } else {
        (unfocused, focused_style)
    };
    let buttons = Line::from(vec![
        Span::styled("  Choose Folder  ", choose_style),
        Span::raw("     "),
        Span::styled("  Cancel  ", cancel_style),
    ]);
    f.render_widget(
        Paragraph::new(buttons).alignment(Alignment::Center),
        rows[2],
    );
}
