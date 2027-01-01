//! Modal dialog data types and helpers for the add box.
//!
//! Defines the [`Modal`] enum (the add box, the working-hours editor and the
//! go-to box), the 48 half-hour [`TIME_SLOTS`] used by the window editor, and
//! functions that search for places and describe the results.

use jiff::Timestamp;
use jiff::civil::Time;

use crate::core::cities::{Candidate, fold, search};
use crate::core::model::ClockFormat;
use crate::core::place::split_name;
use crate::core::timezones::parse_zone;
use crate::core::windows::{Weekdays, WorkHours};

/// Which pane of the Edit Window modal currently has focus.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pane {
    /// The work-window start time pane.
    Start,
    /// The work-window end time pane.
    End,
}

/// 48 time slots at 30-minute intervals: (hour, minute).
pub const TIME_SLOTS: [(u8, u8); 48] = {
    let mut slots = [(0u8, 0u8); 48];
    let mut i = 0;
    while i < 48 {
        slots[i] = ((i / 2) as u8, if i % 2 == 0 { 0 } else { 30 });
        i += 1;
    }
    slots
};

/// Find the TIME_SLOTS index closest to the given hour and minute.
/// Snaps to the nearest 30-minute boundary (rounding down).
pub fn time_slot_index_for_time(hour: u8, minute: u8) -> usize {
    let idx = (hour as usize) * 2 + if minute >= 30 { 1 } else { 0 };
    idx.min(TIME_SLOTS.len() - 1)
}

/// Write a TIME_SLOTS entry as a time of day.
pub fn format_time_slot(index: usize, clock: ClockFormat) -> String {
    let (h, m) = TIME_SLOTS[index.min(TIME_SLOTS.len() - 1)];
    clock.time(Time::constant(h as i8, m as i8, 0, 0))
}

/// How a search online is going, in the add box.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OnlineSearch {
    /// The results are from the built-in list.
    NotAsked,
    /// Waiting for the answer to this query.
    Waiting(String),
    /// The results are from the internet.
    Done,
    Failed(String),
}

/// Active modal dialog state.
///
/// Each variant carries all the transient UI state for its dialog
/// (filter text, cursor position, scroll offset, etc.).
#[derive(Debug, Clone, PartialEq)]
pub enum Modal {
    /// Search box for adding a city or time zone.
    AddZone {
        input: String,
        results: Vec<Candidate>,
        selected: usize,
        scroll_offset: usize,
        online: OnlineSearch,
    },
    /// Dual-pane time picker, plus working days, for one place.
    EditWindow {
        /// Index into `ComparisonModel::zones`.
        zone_index: usize,
        active_pane: Pane,
        start_selected: usize,
        start_scroll_offset: usize,
        end_selected: usize,
        end_scroll_offset: usize,
        days: Weekdays,
        /// The hours as they were, which may have breaks.
        hours: WorkHours,
    },
    /// Text box for jumping to a time or date.
    GoTo {
        input: String,
        error: Option<String>,
    },
    /// The list of alerts, then timers.
    Alerts { selected: usize },
    /// Text box for a new alert.
    NewAlert {
        input: String,
        error: Option<String>,
    },
    /// Text box for the time of day that the ambient map follows.
    Follow {
        input: String,
        error: Option<String>,
    },
}

/// One line of the add box, as text.
pub struct CandidateText {
    pub name: String,
    /// Region and country, or the zone behind `Local`.
    pub detail: String,
    /// Local time and UTC offset.
    pub time: String,
}

/// Describe a search result for the add box.
pub fn describe(candidate: &Candidate, now_utc: Timestamp, clock: ClockFormat) -> CandidateText {
    let place = candidate.place();
    let city = |name: &str, region: &str, country: &str| {
        let detail = if region.is_empty() || fold(region) == fold(name) {
            country.to_string()
        } else {
            format!("{region}, {country}")
        };
        (name.to_string(), detail)
    };
    let (name, detail) = match candidate {
        Candidate::Local => (place.label(), String::new()),
        Candidate::City(found) => city(found.name, found.region, found.country),
        Candidate::Found(found) => city(&found.name, &found.region, &found.country),
        Candidate::Zone(name) => (name.to_string(), String::new()),
    };
    let time = parse_zone(&place.zone).map_or_else(
        |_| String::new(),
        |handle| {
            let time = clock.time(handle.local_time(now_utc).time());
            let time_width = usize::from(clock.time_width());
            let offset = format_offset(handle.utc_offset_seconds(now_utc));
            format!("{time:>time_width$}  {offset:<9}")
        },
    );
    CandidateText { name, detail, time }
}

/// Results for what has been typed, ignoring a leading `Name=`.
pub fn matches(input: &str) -> Vec<Candidate> {
    search(split_name(input).1)
}

/// Format a UTC offset in seconds as a compact string (e.g. `"UTC+5"` or `"UTC+5:30"`).
fn format_offset(total_seconds: i32) -> String {
    let sign = if total_seconds < 0 { '-' } else { '+' };
    let abs = total_seconds.unsigned_abs();
    let hours = abs / 3600;
    let minutes = (abs % 3600) / 60;
    if minutes == 0 {
        format!("UTC{sign}{hours}")
    } else {
        format!("UTC{sign}{hours}:{minutes:02}")
    }
}
