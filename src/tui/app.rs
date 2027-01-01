//! TUI event loop.
//!
//! Sets up a raw-mode alternate-screen terminal via [`ratatui::init`], enters a
//! poll-based loop that refreshes the clock, renders via [`render_to_buffer`],
//! and dispatches keyboard events to [`AppState`] methods. Modal dialogs and the
//! help overlay intercept keys before the main keybinding table.

use anyhow::Result;
use crossterm::event::{self, Event, KeyCode, KeyEventKind, KeyModifiers};
use jiff::Timestamp;
use std::time::Duration;

use crate::core::windows::WEEK;
use crate::tui::forms::Modal;
use crate::tui::state::AppState;
use crate::tui::view::render_to_buffer;

/// Enter the interactive TUI, blocking until the user quits.
pub fn run(mut state: AppState) -> Result<()> {
    let mut terminal = ratatui::init();
    let _guard = TerminalGuard;

    // The screen only changes on input and when a minute passes.
    let mut redraw = true;
    loop {
        redraw |= state.refresh_now(Timestamp::now())?;
        if redraw {
            terminal.draw(|frame| {
                let area = frame.area();
                render_to_buffer(frame.buffer_mut(), area, &state);
            })?;
        }

        redraw = event::poll(Duration::from_millis(100))?;
        if !redraw {
            continue;
        }

        let Event::Key(key) = event::read()? else {
            continue;
        };

        if key.kind != KeyEventKind::Press {
            continue;
        }

        if state.show_help {
            match key.code {
                KeyCode::Esc | KeyCode::Char('?') => state.show_help = false,
                KeyCode::Char(' ') | KeyCode::Right | KeyCode::Down | KeyCode::PageDown => {
                    state.help_page += 1;
                }
                _ => {}
            }
            continue;
        }

        if let Some(modal) = &state.modal {
            let is_edit_window = matches!(modal, Modal::EditWindow { .. });
            match key.code {
                KeyCode::Esc => state.cancel_modal(),
                KeyCode::Enter => {
                    if let Err(error) = state.submit_modal() {
                        state.status = Some(error.to_string());
                    }
                }
                KeyCode::Tab if is_edit_window => state.edit_window_switch_pane(),
                KeyCode::Up | KeyCode::Char('k') if is_edit_window => state.edit_window_up(),
                KeyCode::Down | KeyCode::Char('j') if is_edit_window => state.edit_window_down(),
                KeyCode::Char(ch @ '1'..='7') if is_edit_window => {
                    state.edit_window_toggle_day(WEEK[ch as usize - '1' as usize]);
                }
                KeyCode::Backspace if !is_edit_window => state.pop_modal_char(),
                KeyCode::Up if !is_edit_window => state.picker_up(),
                KeyCode::Down if !is_edit_window => state.picker_down(),
                KeyCode::Char(ch) if !is_edit_window => state.push_modal_char(ch),
                _ => {}
            }
            continue;
        }

        let shift = key.modifiers.contains(KeyModifiers::SHIFT);
        match key.code {
            KeyCode::Char('q') => break,
            KeyCode::Char('o') => state.cycle_sort_mode(),
            KeyCode::Char('a') => state.open_add_zone(),
            KeyCode::Char('x') => {
                if let Err(error) = state.remove_selected() {
                    state.status = Some(error.to_string());
                }
            }
            KeyCode::Char('J') => state.move_down(),
            KeyCode::Char('K') => state.move_up(),
            KeyCode::Char('e') => state.open_edit_window(),
            KeyCode::Char('*') => state.toggle_home(),
            KeyCode::Char('g') => state.open_goto(),
            KeyCode::Char('s') => {
                state.status = Some(match state.save() {
                    Ok(()) => "Saved".to_string(),
                    Err(error) => format!("{error:#}"),
                });
            }
            KeyCode::Left if shift => state.shift_hours(-1),
            KeyCode::Right if shift => state.shift_hours(1),
            KeyCode::Left | KeyCode::Char('h') => state.step(-1),
            KeyCode::Right | KeyCode::Char('l') => state.step(1),
            KeyCode::PageUp => state.shift_day(false),
            KeyCode::PageDown => state.shift_day(true),
            KeyCode::Up | KeyCode::Char('k') => state.focus_up(),
            KeyCode::Down | KeyCode::Char('j') => state.focus_down(),
            KeyCode::Char('n') => state.jump_to_now(),
            KeyCode::Char('m') => state.cycle_view(),
            KeyCode::Enter => state.toggle_focus(),
            KeyCode::Esc => state.focus = false,
            KeyCode::Char('t') => state.toggle_clock(),
            KeyCode::Char('L') => state.toggle_map_labels(),
            KeyCode::Char('N') => state.cycle_night_shade(),
            KeyCode::Char('O') => state.toggle_overlap_row(),
            KeyCode::Char('?') => state.open_help(),
            _ => {}
        }
    }

    Ok(())
}

/// RAII guard that restores terminal state on drop via [`ratatui::restore`].
///
/// Ensures the terminal is cleaned up after a panic or early return.
struct TerminalGuard;

impl Drop for TerminalGuard {
    fn drop(&mut self) {
        ratatui::restore();
    }
}
