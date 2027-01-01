//! Core domain logic for timezone comparison.
//!
//! This module contains the data model, timezone resolution, and work-window
//! definitions used to compute overlap between participants in different zones.

/// The bundled city list and search.
pub mod alerts;
pub mod cities;
pub mod exchanges;
/// Parsing for the go-to box (`15:30`, `+2h`, `2027-03-28 09:00`).
pub mod goto;
/// Domain model: session config, minute-level bitmap, overlap analysis.
pub mod model;
/// A named place on the user's list.
pub mod place;
/// Timezone parsing, IANA lookup, and UTC-offset helpers.
pub mod timezones;
pub mod weather;
/// Working hours, working days and shoulder time.
pub mod windows;
