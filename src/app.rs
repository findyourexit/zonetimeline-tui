//! Top-level application entry point.
//!
//! Parses CLI arguments, loads and merges configuration, then starts the TUI or
//! prints what was asked for.

use std::io::{ErrorKind, IsTerminal, Write, stdout};
use std::thread::sleep;
use std::time::Duration;

use anyhow::Result;
use clap::{CommandFactory, Parser};
use jiff::Timestamp;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;

use crate::cli::{Cli, Command, Output};
use crate::config::{
    ConfigRoots, FileConfig, Store, load_config, locate_config, merge_with_cli, reset_config,
};
use crate::core::model::{ComparisonModel, SessionConfig, compute_display_order};
use crate::core::timezones::all_timezones;
use crate::render::ansi;
use crate::render::json::render_json;
use crate::render::line::{self, Markup};
use crate::render::plain::render_plain;
use crate::tui::palette::{Capability, Palette};
use crate::tui::state::AppState;
use crate::tui::view::render_to_buffer_with_palette;
use crate::updates;

/// Size of `--once` when there is no terminal to fill.
const PRINT_SIZE: (u16, u16) = (120, 40);

/// Run the application.
///
/// Handles subcommands and `--reset` directly, otherwise builds a [`ComparisonModel`]
/// from config + CLI and prints it or opens it in the TUI.
pub fn run() -> Result<()> {
    let cli = Cli::parse();

    if let Some(command) = &cli.command {
        print(&match command {
            Command::List => all_timezones().join("\n") + "\n",
            Command::Completions { shell } => {
                let mut script = Vec::new();
                clap_complete::generate(*shell, &mut Cli::command(), "ztl", &mut script);
                String::from_utf8(script)?
            }
        })?;
        return Ok(());
    }

    let roots = ConfigRoots::from_project_dirs()?;
    let source = locate_config(cli.config.clone(), &roots);

    if cli.reset {
        match reset_config(&source)? {
            Some(backup) => println!("Settings reset. The old file is at {}", backup.display()),
            None => println!("Settings reset."),
        }
        return Ok(());
    }

    let session_only = !(cli.places.is_empty() && cli.zones.is_empty() && cli.zone.is_empty());
    let (file, store, notice) = match load_config(&source) {
        Ok((file, unknown)) => {
            let notice = (!unknown.is_empty())
                .then(|| format!("Unknown settings in the config: {}", unknown.join(", ")));
            let store = Store::new(source, file.clone(), session_only);
            (file, store, notice)
        }
        // A script should fail; a person can carry on with the defaults.
        Err(error) if cli.output().is_some() || !stdout().is_terminal() => return Err(error),
        Err(_) => {
            let message = "Config has an error: using defaults, not saving (ztl --plain shows it)";
            (
                FileConfig::default(),
                Store::unreadable(source),
                Some(message.to_string()),
            )
        }
    };
    let unreadable = store.is_unreadable();

    let now = Timestamp::now();
    let mut session = merge_with_cli(&cli, &file)?;
    let output = cli
        .output()
        .or_else(|| session.plain.then_some(Output::Plain));
    if output.is_some()
        && let Some(notice) = &notice
    {
        eprintln!("ztl: {notice}");
    }
    // The TUI switches to exchanges itself, so that it can switch back.
    if cli.exchanges && output.is_some() {
        session = session.with_exchanges();
    }
    if output == Some(Output::Watch) {
        return watch(&session);
    }
    let instant = session.pinned_start(now).unwrap_or(now);
    let model = ComparisonModel::build(session, instant)?;
    if let Some(output) = output {
        print(&render(output, model, now, cli.size)?)?;
        return Ok(());
    }

    let mut state = AppState::new(model, now);
    state.store = Some(store);
    if cli.exchanges {
        state.toggle_exchanges();
    }
    if cli.ambient {
        state.open_ambient();
    }
    state.status = notice;
    // Keep it for another time if it would go unseen, or hide a more urgent message.
    if !cli.ambient && !unreadable {
        let used_before = roots.new_config_path.exists() || roots.legacy_config_path.exists();
        state.updated = updates::record_path()
            .is_some_and(|path| updates::is_news(&path, updates::VERSION, used_before));
        if state.updated {
            let version = updates::VERSION;
            state.status = Some(format!("Updated to {version}: press ? for what's new"));
        }
    }
    crate::tui::app::run(state)
}

/// What to print for `output`.
fn render(
    output: Output,
    model: ComparisonModel,
    now: Timestamp,
    size: Option<(u16, u16)>,
) -> Result<String> {
    let session = model.session();
    let order = compute_display_order(&model.zones, session.sort_mode, model.instant);
    Ok(match output {
        Output::Plain => render_plain(&model, session.width.unwrap_or(96), &order),
        Output::Json => render_json(&model, &order)? + "\n",
        Output::Tmux => {
            // tmux itself adapts colours to the terminal it is in.
            let palette = Palette::themed(Capability::Truecolor, session.theme);
            let entries = line::entries(&model, &order, &palette);
            line::write(&entries, Markup::Tmux, None) + "\n"
        }
        Output::Line | Output::Watch => one_line(&model, None) + "\n",
        Output::Once => {
            let styled = stdout().is_terminal();
            let palette = if styled {
                Palette::from_env(session.theme)
            } else {
                Palette::new(Capability::Monochrome)
            };
            let (width, height) = size
                .or_else(|| {
                    // A row less, so that the prompt does not push the top off.
                    let (width, height) = crossterm::terminal::size().ok().filter(|_| styled)?;
                    Some((width, height.saturating_sub(1).max(1)))
                })
                .unwrap_or(PRINT_SIZE);
            let area = Rect::new(0, 0, width, height);
            let mut buffer = Buffer::empty(area);
            let mut state = AppState::new(model, now);
            state.offline = Some("printing never goes online");
            state.show_keys = false;
            render_to_buffer_with_palette(&mut buffer, area, &state, &palette);
            ansi::screen(&buffer, styled)
        }
    })
}

/// Every place on one line, in colour if that goes to a terminal.
fn one_line(model: &ComparisonModel, columns: Option<usize>) -> String {
    let session = model.session();
    let palette = Palette::from_env(session.theme);
    let order = compute_display_order(&model.zones, session.sort_mode, model.instant);
    let entries = line::entries(model, &order, &palette);
    let markup = if stdout().is_terminal() && palette.capability() != Capability::Monochrome {
        Markup::Ansi
    } else {
        Markup::None
    };
    line::write(&entries, markup, columns)
}

/// Keep a line of times up to date: in place on a terminal, otherwise on a new line
/// each minute.
fn watch(session: &SessionConfig) -> Result<()> {
    let is_terminal = stdout().is_terminal();
    let mut shown = None;
    loop {
        let now = Timestamp::now();
        // Leaves the last column free, as some terminals wrap when it is used.
        let size = crossterm::terminal::size().ok().filter(|_| is_terminal);
        let columns = size.map(|(width, _)| usize::from(width).saturating_sub(1));
        let wanted = Some((now.as_second().div_euclid(60), columns));
        if shown != wanted {
            shown = wanted;
            let line = one_line(&ComparisonModel::build(session.clone(), now)?, columns);
            let text = if is_terminal {
                format!("\r{line}\x1b[K")
            } else {
                line + "\n"
            };
            if !print(&text)? {
                return Ok(());
            }
        }
        let into_second = Timestamp::now().subsec_millisecond().unsigned_abs();
        sleep(Duration::from_millis(1000 - u64::from(into_second)));
    }
}

/// Print `text` at once. Returns whether anyone is still reading.
fn print(text: &str) -> Result<bool> {
    let mut stdout = stdout().lock();
    match stdout
        .write_all(text.as_bytes())
        .and_then(|()| stdout.flush())
    {
        Ok(()) => Ok(true),
        // Whatever read it, such as `head`, has seen enough.
        Err(error) if error.kind() == ErrorKind::BrokenPipe => Ok(false),
        Err(error) => Err(error.into()),
    }
}
