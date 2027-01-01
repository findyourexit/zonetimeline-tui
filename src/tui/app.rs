//! TUI event loop.
//!
//! Sets up a raw-mode alternate-screen terminal via [`ratatui::init`], then draws
//! with [`render_to_buffer`] and hands events to [`Input`] until the user quits.

use std::io::stdout;
use std::time::Duration;

use anyhow::Result;
use crossterm::event::{self, DisableMouseCapture, EnableMouseCapture, Event, KeyEventKind};
use crossterm::execute;
use jiff::Timestamp;

use crate::online::{self, Client};
use crate::tui::input::Input;
use crate::tui::notify;
use crate::tui::state::AppState;
use crate::tui::view::render_to_buffer;

/// How often to look at the clock while nothing happens.
const TICK: Duration = Duration::from_millis(100);
/// The same while the map moves by itself.
const FRAME: Duration = Duration::from_millis(40);

/// Enter the interactive TUI, blocking until the user quits.
pub fn run(mut state: AppState) -> Result<()> {
    let mut terminal = ratatui::init();
    let _guard = TerminalGuard {
        mouse: state.session.mouse,
    };
    if state.session.mouse {
        execute!(stdout(), EnableMouseCapture)?;
    }

    state.offline = online::blocked();
    let client = Client::default();
    let mut input = Input::default();
    // The screen only changes on input, while the map moves, and when a minute
    // passes, or for the ambient view a second.
    let mut redraw = true;
    loop {
        let now = Timestamp::now();
        redraw |= state.refresh_now(now)?;
        redraw |= state.tick_ambient(now);
        redraw |= state.tick_map(now, input.targets.map);
        let due = state.due_alerts(now);
        if !due.is_empty() {
            redraw = true;
            if state.session.alert_bell {
                notify::bell();
            }
            if state.session.alert_desktop && !due.iter().all(|text| notify::desktop(text)) {
                state.status = Some("Desktop notifications aren't available here".to_string());
            }
        }
        for reply in client.replies() {
            state.receive(reply, now);
            redraw = true;
        }
        for request in state.online_requests(now) {
            client.send(request);
        }
        if redraw {
            terminal.draw(|frame| {
                let area = frame.area();
                input.targets = render_to_buffer(frame.buffer_mut(), area, &state);
            })?;
        }

        // Take everything that is waiting before drawing again, so that a held key
        // or a drag never falls behind.
        redraw = false;
        let mut wait = if state.map_is_gliding() || state.ambient_is_turning() {
            FRAME
        } else {
            TICK
        };
        while event::poll(wait)? {
            wait = Duration::ZERO;
            match event::read()? {
                Event::Key(key) if key.kind == KeyEventKind::Press => {
                    if input.key(&mut state, key) {
                        return Ok(());
                    }
                    redraw = true;
                }
                Event::Mouse(mouse) => redraw |= input.mouse(&mut state, mouse),
                Event::Resize(..) => redraw = true,
                _ => {}
            }
        }
    }
}

/// RAII guard that restores terminal state on drop via [`ratatui::restore`].
///
/// Ensures the terminal is cleaned up after a panic or early return.
struct TerminalGuard {
    mouse: bool,
}

impl Drop for TerminalGuard {
    fn drop(&mut self) {
        if self.mouse {
            let _ = execute!(stdout(), DisableMouseCapture);
        }
        ratatui::restore();
    }
}
