//! Top-level application entry point.
//!
//! Parses CLI arguments, loads and merges configuration, then dispatches
//! to either the interactive TUI or plain-text output mode.

use std::io::IsTerminal;

use anyhow::Result;
use clap::Parser;
use jiff::Timestamp;

use crate::cli::{Cli, Command};
use crate::config::{
    ConfigRoots, FileConfig, Store, load_file_config, locate_config, merge_with_cli, reset_config,
};
use crate::core::model::{ComparisonModel, compute_display_order};
use crate::core::timezones::all_timezones;
use crate::render::plain::render_plain;
use crate::tui::state::AppState;

/// Run the application.
///
/// Handles the `list` subcommand directly, otherwise builds a
/// [`ComparisonModel`] from config + CLI and renders output in
/// plain or TUI mode.
pub fn run() -> Result<()> {
    let cli = Cli::parse();

    if matches!(cli.command, Some(Command::List)) {
        for timezone in all_timezones() {
            println!("{timezone}");
        }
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
    let (file, store, load_error) = match load_file_config(&source) {
        Ok(file) => {
            let store = Store::new(source, file.clone(), session_only);
            (file, store, None)
        }
        // A script should fail; a person can carry on with the defaults.
        Err(error) if cli.plain || !std::io::stdout().is_terminal() => return Err(error),
        Err(_) => {
            let message = "Config has an error: using defaults, not saving (ztl --plain shows it)";
            (
                FileConfig::default(),
                Store::unreadable(source),
                Some(message.to_string()),
            )
        }
    };

    let now = Timestamp::now();
    let session = merge_with_cli(&cli, &file)?;
    let instant = session.pinned_start(now).unwrap_or(now);
    let model = ComparisonModel::build(session, instant)?;

    if model.session().plain {
        let display_order = compute_display_order(&model.zones, model.session().sort_mode, instant);
        print!(
            "{}",
            render_plain(&model, model.session().width.unwrap_or(96), &display_order)
        );
        return Ok(());
    }

    let mut state = AppState::new(model, now);
    state.store = Some(store);
    state.status = load_error;
    crate::tui::app::run(state)
}
