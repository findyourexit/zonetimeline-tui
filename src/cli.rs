//! CLI argument parsing via `clap` derive macros.
//!
//! Defines the top-level [`Cli`] struct and the optional [`Command`] subcommand.

use std::path::PathBuf;

use clap::{Parser, Subcommand, value_parser};
use clap_complete::Shell;
use jiff::civil::Time;

use crate::core::model::{MAX_SHOULDER_HOURS, ThemeName};

/// Top-level CLI arguments for `ztl`.
#[derive(Debug, Parser)]
#[command(
    name = "ztl",
    about = "A world clock for the terminal that finds the best times to meet",
    version
)]
pub struct Cli {
    /// Show only these places for this session: cities or timezones, with an optional name
    /// (e.g. `ztl Naples "Mum=Europe/London"`).
    #[arg(value_name = "PLACE")]
    pub places: Vec<String>,

    /// Start at this UTC time today, as `HH` or `HH:MM` (defaults to now).
    #[arg(short = 't', long, value_parser = parse_hhmm)]
    pub time: Option<Time>,

    /// Number of hours to display, centred on the current time (defaults to the whole day at home).
    #[arg(short = 'n', long)]
    pub nhours: Option<u16>,

    /// Add a city or timezone to your list for this session (repeatable, e.g. `-z Boston -z Europe/London`).
    #[arg(short = 'z', long)]
    pub zone: Vec<String>,

    /// Show only these cities or timezones for this session, comma-separated (e.g. `-Z Boston,Europe/London`).
    #[arg(short = 'Z', long, value_delimiter = ',')]
    pub zones: Vec<String>,

    /// Path to a TOML config file (overrides default search paths).
    #[arg(short = 'c', long)]
    pub config: Option<PathBuf>,

    /// Plain-text output width in columns.
    #[arg(short = 'w', long)]
    pub width: Option<u16>,

    /// Print a text timeline and exit.
    #[arg(long, group = "output")]
    pub plain: bool,

    /// Print every place and the best meeting times as JSON and exit.
    #[arg(long, group = "output")]
    pub json: bool,

    /// Print the time in every place on one line and exit, for a status bar.
    #[arg(long, group = "output")]
    pub line: bool,

    /// Like `--line`, with tmux colour codes.
    #[arg(long, group = "output")]
    pub tmux: bool,

    /// Like `--line`, updating every minute until interrupted.
    #[arg(long, group = "output", conflicts_with = "time")]
    pub watch: bool,

    /// Print the main screen once and exit.
    #[arg(long, group = "output")]
    pub once: bool,

    /// Size of `--once` in columns and rows, such as `120x40` (defaults to the terminal's).
    #[arg(long, value_name = "WxH", requires = "once", value_parser = parse_size)]
    pub size: Option<(u16, u16)>,

    /// Colours of the TUI, for this session.
    #[arg(long, value_name = "NAME")]
    pub theme: Option<ThemeName>,

    /// Open with the map alone.
    #[arg(long, conflicts_with_all = ["plain", "json", "line", "tmux", "watch"])]
    pub map: bool,

    /// Show major stock exchanges and their trading hours instead of places.
    #[arg(long, conflicts_with_all = ["places", "zone", "zones"])]
    pub exchanges: bool,

    /// Open the ambient view: a big clock over the map.
    #[arg(long, conflicts_with_all = ["output", "time", "map"])]
    pub ambient: bool,

    /// Leave the mouse to the terminal, for selecting text.
    #[arg(long)]
    pub no_mouse: bool,

    /// Hours before and after work that count as shoulder time, up to 24 (default: 1).
    #[arg(long, value_parser = value_parser!(u16).range(..=i64::from(MAX_SHOULDER_HOURS)))]
    pub shoulder_hours: Option<u16>,

    /// Reset saved places and settings to the defaults, keeping a backup.
    #[arg(long, conflicts_with_all = ["places", "time", "nhours", "zone", "zones", "width", "output", "size", "theme", "map", "exchanges", "ambient", "no_mouse", "shoulder_hours"])]
    pub reset: bool,

    /// Optional subcommand (e.g. `list`).
    #[command(subcommand)]
    pub command: Option<Command>,
}

/// Something to print instead of starting the TUI.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Output {
    Plain,
    Json,
    Line,
    Tmux,
    Watch,
    Once,
}

impl Cli {
    /// What to print, if anything was asked for.
    pub fn output(&self) -> Option<Output> {
        [
            (self.plain, Output::Plain),
            (self.json, Output::Json),
            (self.line, Output::Line),
            (self.tmux, Output::Tmux),
            (self.watch, Output::Watch),
            (self.once, Output::Once),
        ]
        .into_iter()
        .find_map(|(asked, output)| asked.then_some(output))
    }
}

/// Available subcommands.
#[derive(Debug, Clone, PartialEq, Eq, Subcommand)]
pub enum Command {
    /// Print all known timezone identifiers and exit.
    List,
    /// Print a script that completes `ztl` commands in your shell.
    Completions { shell: Shell },
}

// Parse a time string in `HH` or `HH:MM` format into a [`Time`].
fn parse_hhmm(input: &str) -> Result<Time, String> {
    Time::strptime("%H:%M", input)
        .or_else(|_| Time::strptime("%H", input))
        .map_err(|_| format!("{input} is not valid time HH[:MM]"))
}

/// Parse a size such as `120x40`.
fn parse_size(input: &str) -> Result<(u16, u16), String> {
    const RANGE: std::ops::RangeInclusive<u16> = 1..=1000;
    input
        .split_once(['x', 'X'])
        .and_then(|(width, height)| Some((width.parse().ok()?, height.parse().ok()?)))
        .filter(|(width, height)| RANGE.contains(width) && RANGE.contains(height))
        .ok_or_else(|| format!("{input} is not a size such as 120x40, up to 1000x1000"))
}

#[cfg(test)]
mod tests {
    use super::Cli;
    use clap::Parser;

    #[test]
    fn map_conflicts_with_plain() {
        let err = Cli::try_parse_from(["ztl", "--map", "--plain"])
            .expect_err("--map and --plain must be mutually exclusive");
        assert_eq!(err.kind(), clap::error::ErrorKind::ArgumentConflict);
    }

    #[test]
    fn map_alone_parses() {
        let cli = Cli::try_parse_from(["ztl", "--map"]).expect("--map alone is valid");
        assert!(cli.map && !cli.plain);
    }
}
