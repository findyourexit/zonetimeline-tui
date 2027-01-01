//! What keys and the mouse do.
//!
//! [`Input`] turns terminal events into calls on [`AppState`]. Dialogs and overlays
//! get keys before the main screen does. The mouse goes by [`Targets`], which
//! records where the last frame drew things.

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind};
use jiff::{SignedDuration, Timestamp};
use ratatui::layout::Position;

use crate::core::windows::WEEK;
use crate::tui::forms::Modal;
use crate::tui::state::AppState;
use crate::tui::view::Targets;

/// Shown when a map key is pressed while there is no map.
const NO_MAP: &str = "The map isn't on screen (press m, or enlarge the window)";
/// Shown when the map is moved up or down while it has its full height.
const NO_ROOM: &str = "Zoom in with + to move the map up and down";
/// Shown when the theme is changed where that makes no difference.
const NO_THEMES: &str = "Themes need a terminal with 24-bit colour (COLORTERM=truecolor)";
/// Share of the map that one key press moves it by.
const PAN_SHARE: f64 = 0.125;

/// Input state that outlives a single event.
#[derive(Debug, Default)]
pub struct Input {
    /// Where things are on screen.
    pub targets: Targets,
    drag: Option<Drag>,
}

/// What the mouse is doing while its button is held.
#[derive(Debug, Clone, Copy)]
enum Drag {
    /// Moving through a timeline that stays put.
    Scrub,
    /// Pulling along a timeline that is centred on the time being looked at.
    Slide {
        from_column: u16,
        from: Timestamp,
        moved: bool,
    },
    /// Pulling the map along, from the cell it was last at.
    Map { x: u16, y: u16 },
}

impl Input {
    /// Handle a key press. Returns whether to quit.
    pub fn key(&mut self, state: &mut AppState, key: KeyEvent) -> bool {
        // Any key means an alert has been seen. Esc does no more than that.
        let was_ringing = !std::mem::take(&mut state.ringing).is_empty();
        if was_ringing && key.code == KeyCode::Esc {
            return false;
        }
        if state.show_help {
            match key.code {
                KeyCode::Esc | KeyCode::Char('?') => state.show_help = false,
                KeyCode::Char(' ') | KeyCode::Right | KeyCode::Down | KeyCode::PageDown => {
                    state.help_page += 1;
                }
                KeyCode::Left | KeyCode::Up | KeyCode::PageUp => {
                    state.help_page = state.help_page.saturating_sub(1);
                }
                _ => {}
            }
            return false;
        }
        if state.show_clock_changes {
            match key.code {
                KeyCode::Esc | KeyCode::Char('D') => state.show_clock_changes = false,
                KeyCode::Up | KeyCode::Char('k') => state.focus_up(),
                KeyCode::Down | KeyCode::Char('j') => state.focus_down(),
                _ => {}
            }
            return false;
        }
        if state.modal.is_some() {
            modal_key(state, key);
            return false;
        }
        if state.ambient.is_some() {
            return self.ambient_key(state, key);
        }

        // Option with left and right arrives as Alt+b and Alt+f in some terminals.
        let alt = key.modifiers.contains(KeyModifiers::ALT);
        let pan = alt || key.modifiers.contains(KeyModifiers::CONTROL);
        match key.code {
            KeyCode::Left if pan => self.pan(state, -1.0, 0.0),
            KeyCode::Right if pan => self.pan(state, 1.0, 0.0),
            KeyCode::Up if pan => self.pan(state, 0.0, -1.0),
            KeyCode::Down if pan => self.pan(state, 0.0, 1.0),
            KeyCode::Char('b') if alt => self.pan(state, -1.0, 0.0),
            KeyCode::Char('f') if alt => self.pan(state, 1.0, 0.0),
            KeyCode::Char('+' | '=') => self.zoom_map(state, true),
            KeyCode::Char('-' | '_') => self.zoom_map(state, false),
            KeyCode::Char('T') if !self.targets.themed => {
                state.status = Some(NO_THEMES.to_string());
            }
            _ => return main_key(state, key),
        }
        false
    }

    /// Keys of the ambient view. Returns whether to quit.
    fn ambient_key(&self, state: &mut AppState, key: KeyEvent) -> bool {
        match key.code {
            KeyCode::Char('q') => return true,
            KeyCode::Esc | KeyCode::Char('V') => {
                state.ambient = None;
                return false;
            }
            KeyCode::Left | KeyCode::Char('h') => state.step_ambient(false),
            KeyCode::Right | KeyCode::Char('l') => state.step_ambient(true),
            KeyCode::Char('m') => state.cycle_ambient_map(),
            KeyCode::Char('g') => state.open_follow(),
            KeyCode::Char('A') => state.open_alerts(),
            KeyCode::Char('M') => state.toggle_exchanges(),
            KeyCode::Char('t') => state.toggle_clock(),
            KeyCode::Char('W') => state.cycle_weather(),
            KeyCode::Char('T') if self.targets.themed => state.cycle_theme(),
            KeyCode::Char('L') => state.toggle_map_labels(),
            KeyCode::Char('N') => state.cycle_night_shade(),
            _ => {}
        }
        if let Some(ambient) = &mut state.ambient {
            if key.code == KeyCode::Char(' ') {
                ambient.resume();
            }
            ambient.show_keys();
        }
        false
    }

    fn zoom_map(&self, state: &mut AppState, closer: bool) {
        match self.targets.map {
            Some(area) => state.zoom_map(area, closer, None),
            None => state.status = Some(NO_MAP.to_string()),
        }
    }

    fn pan(&self, state: &mut AppState, across: f64, down: f64) {
        match self.targets.map {
            Some(_) if down != 0.0 && state.map_zoom == 0 => {
                state.status = Some(NO_ROOM.to_string());
            }
            Some(area) => {
                // The map may be narrower than the area it is in.
                let cells = state.map_viewport(area).map_or(area, |view| view.cells);
                state.pan_map(
                    area,
                    across * PAN_SHARE * f64::from(cells.width),
                    down * PAN_SHARE * f64::from(cells.height),
                );
            }
            None => state.status = Some(NO_MAP.to_string()),
        }
    }

    /// Handle a mouse event. Returns whether it changed anything.
    pub fn mouse(&mut self, state: &mut AppState, event: MouseEvent) -> bool {
        let (x, y) = (event.column, event.row);
        if matches!(event.kind, MouseEventKind::Down(_)) && !state.ringing.is_empty() {
            state.ringing.clear();
            return true;
        }
        if state.ambient.is_some() && state.modal.is_none() {
            return false;
        }
        if state.modal.is_some() || state.show_help || state.show_clock_changes {
            self.drag = None;
            let code = match event.kind {
                MouseEventKind::ScrollUp => KeyCode::Up,
                MouseEventKind::ScrollDown => KeyCode::Down,
                _ => return false,
            };
            self.key(state, KeyEvent::from(code));
            return true;
        }
        match event.kind {
            MouseEventKind::ScrollUp => self.scroll(state, x, y, true),
            MouseEventKind::ScrollDown => self.scroll(state, x, y, false),
            MouseEventKind::Down(MouseButton::Left) => self.press(state, x, y),
            MouseEventKind::Drag(MouseButton::Left) => return self.pull(state, x, y),
            MouseEventKind::Up(MouseButton::Left) => {
                let Some(Drag::Slide { moved: false, .. }) = self.drag.take() else {
                    return false;
                };
                self.go_to_column(state, x);
            }
            _ => return false,
        }
        true
    }

    fn scroll(&mut self, state: &mut AppState, x: u16, y: u16, up: bool) {
        let at = Position::new(x, y);
        match self.targets.map {
            Some(area) if area.contains(at) => state.zoom_map(area, up, Some((x, y))),
            _ if self.targets.bars.contains(at) => state.zoom_timeline(up),
            _ if up => state.focus_up(),
            _ => state.focus_down(),
        }
    }

    fn press(&mut self, state: &mut AppState, x: u16, y: u16) {
        let at = Position::new(x, y);
        self.drag = None;
        let row = self.targets.rows.iter().find(|(line, _)| *line == y);
        let mark = self
            .targets
            .marks
            .iter()
            .find(|(area, _)| area.contains(at));
        if self.targets.chip.contains(at) {
            state.jump_to_now();
        } else if self.targets.map.is_some_and(|area| area.contains(at)) {
            if let Some((_, row)) = mark {
                state.select(*row);
            }
            self.drag = Some(Drag::Map { x, y });
        } else {
            if let Some((_, row)) = row {
                state.select(*row);
            }
            if self.targets.bars.contains(at) {
                if state.timeline_is_centred() {
                    self.drag = Some(Drag::Slide {
                        from_column: x,
                        from: state.instant(),
                        moved: false,
                    });
                } else {
                    self.drag = Some(Drag::Scrub);
                    self.go_to_column(state, x);
                }
            }
        }
    }

    fn pull(&mut self, state: &mut AppState, x: u16, y: u16) -> bool {
        match &mut self.drag {
            None => return false,
            Some(Drag::Scrub) => self.go_to_column(state, x),
            Some(Drag::Slide {
                from_column,
                from,
                moved,
            }) => {
                let columns = i64::from(x) - i64::from(*from_column);
                *moved |= columns != 0;
                let (_, minutes) = state.timeline();
                let back = columns * minutes / i64::from(self.targets.bars.width.max(1));
                if *moved && let Ok(instant) = from.checked_sub(SignedDuration::from_mins(back)) {
                    state.go_to(instant);
                }
            }
            Some(Drag::Map {
                x: last_x,
                y: last_y,
            }) => {
                let Some(area) = self.targets.map else {
                    return false;
                };
                let columns = f64::from(*last_x) - f64::from(x);
                let rows = f64::from(*last_y) - f64::from(y);
                (*last_x, *last_y) = (x, y);
                state.pan_map(area, columns, rows);
            }
        }
        true
    }

    /// Look at the time under a column of the bars, or at the nearest end of them.
    fn go_to_column(&self, state: &mut AppState, x: u16) {
        let bars = self.targets.bars;
        if bars.width > 0 {
            let column = x.clamp(bars.x, bars.right() - 1) - bars.x;
            state.go_to(state.time_at_column(column, bars.width));
        }
    }
}

fn modal_key(state: &mut AppState, key: KeyEvent) {
    if matches!(state.modal, Some(Modal::Alerts { .. })) {
        match key.code {
            KeyCode::Esc | KeyCode::Char('A') => state.cancel_modal(),
            KeyCode::Up | KeyCode::Char('k') => state.picker_up(),
            KeyCode::Down | KeyCode::Char('j') => state.picker_down(),
            KeyCode::Char('n' | 'a') | KeyCode::Enter => state.open_new_alert(),
            KeyCode::Char('x' | 'd') | KeyCode::Delete => state.delete_alert(),
            _ => {}
        }
        return;
    }
    let is_edit_window = matches!(state.modal, Some(Modal::EditWindow { .. }));
    match key.code {
        KeyCode::Esc => state.cancel_modal(),
        KeyCode::Enter => {
            if let Err(error) = state.submit_modal() {
                state.status = Some(error.to_string());
            }
        }
        KeyCode::Tab if is_edit_window => state.edit_window_switch_pane(),
        KeyCode::Tab => state.search_online(),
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
}

/// Keys of the main screen that don't depend on where things are. Returns whether
/// to quit.
fn main_key(state: &mut AppState, key: KeyEvent) -> bool {
    let shift = key.modifiers.contains(KeyModifiers::SHIFT);
    match key.code {
        KeyCode::Char('q') => return true,
        KeyCode::Char('a' | 'x' | 'J' | 'K' | 'e' | 'w' | '*') if !state.can_edit_places() => {}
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
        KeyCode::Char('w') => state.cycle_hours_preset(),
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
        KeyCode::Char('b') => state.go_to_best(true),
        KeyCode::Char('B') => state.go_to_best(false),
        KeyCode::Char(']') => state.zoom_timeline(true),
        KeyCode::Char('[') => state.zoom_timeline(false),
        KeyCode::Char('0') => state.reset_zoom(),
        KeyCode::Up | KeyCode::Char('k') => state.focus_up(),
        KeyCode::Down | KeyCode::Char('j') => state.focus_down(),
        KeyCode::Char('n') => state.jump_to_now(),
        KeyCode::Char('m') => state.cycle_view(),
        KeyCode::Enter => state.toggle_focus(),
        KeyCode::Esc => state.focus = false,
        KeyCode::Char('t') => state.toggle_clock(),
        KeyCode::Char('T') => state.cycle_theme(),
        KeyCode::Char('L') => state.toggle_map_labels(),
        KeyCode::Char('N') => state.cycle_night_shade(),
        KeyCode::Char('O') => state.toggle_overlap_row(),
        KeyCode::Char('A') => state.open_alerts(),
        KeyCode::Char('M') => state.toggle_exchanges(),
        KeyCode::Char('V') => state.open_ambient(),
        KeyCode::Char('W') => state.cycle_weather(),
        KeyCode::Char('D') => state.show_clock_changes = true,
        KeyCode::Char('?') => state.open_help(),
        _ => {}
    }
    false
}
