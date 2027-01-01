//! Terminal UI layer for Zone Timeline.
//!
//! Organizes the TUI into sub-modules: the event loop (`app`), keys and the mouse
//! (`input`), application state machine (`state`), modal/form data types (`forms`),
//! the color palette (`palette`), the ribbon timeline logic (`ribbon`), the world
//! map (`map`), and the rendering layer (`view`).

/// Event loop: terminal setup and frame drawing.
pub mod ambient;
pub mod app;
/// Modal dialog data types, timezone picker entries, and time-slot helpers.
pub mod forms;
/// What keys and the mouse do.
pub mod input;
/// World map data: land by time zone, place locations, and the sun.
pub mod map;
pub mod notify;
/// Color-capability detection and semantic role → style mapping.
pub mod palette;
/// Pure logic behind the bars: how a day's working hours fall on columns.
pub mod ribbon;
/// Application state machine managing focus, zones, sort order, and modals.
pub mod state;
/// Rendering functions that paint the UI into a ratatui `Buffer`.
pub mod view;
pub mod weather;
