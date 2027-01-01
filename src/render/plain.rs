//! Plain-text renderer for `--plain` mode.
//!
//! Produces a fixed-width, human-readable table showing the current time
//! in each configured timezone followed by an hour-by-hour timeline grid.

use jiff::SignedDuration;

use crate::config::DEFAULT_NHOURS;
use crate::core::model::{ComparisonModel, ResolvedZone, top_of_hour};
use crate::core::timezones::{ZoneHandle, format_utc_offset};

/// Row label: the given name, or the zone exactly as configured.
fn zone_label(zone: &ResolvedZone) -> String {
    zone.place
        .name
        .clone()
        .unwrap_or_else(|| ZoneHandle::display_label(&zone.place.zone))
}

/// Render the comparison model as a plain-text string.
///
/// The output contains a header section with the current local time for
/// each zone, then a timeline grid with one row per zone aligned to
/// `width` columns. `display_order` controls the row ordering. UTC always comes
/// first, so an unnamed UTC place is not repeated.
pub fn render_plain(model: &ComparisonModel, width: u16, display_order: &[usize]) -> String {
    let utc_label = "UTC";
    let rows: Vec<(String, &ZoneHandle)> = display_order
        .iter()
        .map(|&index| &model.zones[index])
        .filter(|zone| zone.place.name.is_some() || zone.handle != ZoneHandle::UTC)
        .map(|zone| (zone_label(zone), &zone.handle))
        .collect();
    let header_width = rows
        .iter()
        .map(|(label, _)| label.chars().count())
        .max()
        .unwrap_or(0)
        .max(utc_label.len())
        + 5;
    let nhours = i64::from(model.session().nhours.unwrap_or(DEFAULT_NHOURS));
    // A live clock starts on the hour; an explicit time is kept to the minute.
    let centre = if model.session().anchor_time.is_none() {
        top_of_hour(model.instant)
    } else {
        model.instant
    };
    let hours: Vec<_> = (0..nhours)
        .map(|index| centre + SignedDuration::from_hours(index - nhours / 2))
        .collect();
    let slot_count = hours.len().max(1);
    let offset_width: usize = 8;
    let body_width = usize::from(width)
        .saturating_sub(header_width)
        .saturating_sub(offset_width);
    let cell_width = (body_width / slot_count).max(3);
    let mut lines = Vec::new();

    // Fixed UTC time summary
    let utc_handle = ZoneHandle::UTC;
    let utc_local = utc_handle.local_time(model.instant);
    lines.push(format!(
        "{label:<header_width$}{timestamp}",
        label = format!("{utc_label}:"),
        timestamp = utc_local.strftime("%Y-%m-%d %H:%M:%S"),
    ));

    // User zones in display order
    for (label, handle) in &rows {
        let local_time = handle.local_time(model.instant);
        lines.push(format!(
            "{label:<header_width$}{timestamp}",
            label = format!("{label}:"),
            timestamp = local_time.strftime("%Y-%m-%d %H:%M:%S"),
        ));
    }

    lines.push(String::new());
    lines.push(format!("{:<header_width$}{:<offset_width$}↓↓", "", ""));

    // Fixed UTC timeline row
    {
        let mut row = format!(
            "{:<header_width$}{:<offset_width$}",
            format!("{utc_label}:"),
            format_utc_offset(0)
        );
        for (index, slot) in hours.iter().enumerate() {
            let local_time = utc_handle.local_time(*slot);
            let hour = local_time.strftime("%H").to_string();
            if index + 1 == hours.len() {
                row.push_str(&hour);
            } else {
                row.push_str(&format!("{hour:<cell_width$}"));
            }
        }
        lines.push(row.trim_end().to_string());
    }

    // User zones in display order
    for (label, handle) in &rows {
        let offset_secs = handle.utc_offset_seconds(model.instant);
        let offset_str = format_utc_offset(offset_secs);
        let mut row = format!(
            "{:<header_width$}{:<offset_width$}",
            format!("{label}:"),
            offset_str
        );
        for (index, slot) in hours.iter().enumerate() {
            let local_time = handle.local_time(*slot);
            let hour = local_time.strftime("%H").to_string();
            if index + 1 == hours.len() {
                row.push_str(&hour);
            } else {
                row.push_str(&format!("{hour:<cell_width$}"));
            }
        }
        lines.push(row.trim_end().to_string());
    }

    lines.push(format!("{:<header_width$}{:<offset_width$}↑↑", "", ""));
    lines.push(String::new());
    lines.join("\n")
}
