//! The inside of `ztl`, a world clock for the terminal.
//!
//! This library exists for the `ztl` program and its tests. It is **not a public
//! interface**: anything in it can change in any release, whatever the version number
//! says. To use `ztl` from another program, run `ztl --json`.
//!
//! - [`app`] -- top-level entry point that dispatches to the TUI or prints something
//! - [`cli`] -- command-line argument parsing via clap
//! - [`config`] -- configuration loading/saving (TOML) with legacy fallback
//! - [`core`] -- domain model: places, time zones, working hours, overlap
//! - [`online`] -- the weather and city search, which are off until asked for
//! - [`render`] -- output for scripts and status bars
//! - [`updates`] -- telling people once about a new version
//! - [`tui`] -- interactive terminal UI built on ratatui

/// Top-level entry point; dispatches to the TUI or plain-text renderer.
#[doc(hidden)]
pub mod app;
/// Command-line argument parsing (clap).
#[doc(hidden)]
pub mod cli;
/// Configuration loading, saving, and CLI-merge logic.
#[doc(hidden)]
pub mod config;
mod config_edit;
/// Domain model: timezone entries, work windows, and overlap bitmaps.
#[doc(hidden)]
pub mod core;
#[doc(hidden)]
pub mod online;
/// Plain-text rendering for non-interactive (`--plain`) output.
#[doc(hidden)]
pub mod render;
/// Interactive terminal UI built on ratatui.
#[doc(hidden)]
pub mod tui;
#[doc(hidden)]
pub mod updates;
