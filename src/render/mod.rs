//! Rendering backends for timezone timeline output.

/// Styles and screens as terminal escape codes.
pub mod ansi;
/// Every place and the best meeting times, for other programs.
pub mod json;
/// The time in every place on one line.
pub mod line;
/// Plain-text renderer for non-interactive (`--plain`) mode.
pub mod plain;
