//! Every place and the best meeting times as JSON, for other programs.
//!
//! `docs/scripts.md` documents the format. Adding fields is fine; anything else needs a new
//! [`FORMAT`].

use jiff::Timestamp;
use serde::Serialize;

use crate::core::model::{ComparisonModel, ResolvedZone};
use crate::core::timezones::ZoneHandle;
use crate::tui::map::locations::{Placement, locate_place};
use crate::tui::map::solar;

/// Version of the format.
const FORMAT: u32 = 1;

#[derive(Serialize)]
struct Report<'a> {
    format: u32,
    time: String,
    home: Home<'a>,
    places: Vec<Place<'a>>,
    /// What `best_times` covers.
    range: Range,
    best_times: Vec<BestTime>,
}

#[derive(Serialize)]
struct Home<'a> {
    name: &'a str,
    zone: Option<&'a str>,
    local_time: String,
    utc_offset_minutes: i32,
}

#[derive(Serialize)]
struct Place<'a> {
    name: &'a str,
    zone: Option<&'a str>,
    abbreviation: Option<String>,
    local_time: String,
    utc_offset_minutes: i32,
    minutes_from_home: i32,
    status: &'static str,
    working_hours: String,
    working_days: String,
    daylight: bool,
    location: Option<[f64; 2]>,
    next_clock_change: Option<ClockChange>,
}

#[derive(Serialize)]
struct ClockChange {
    time: String,
    utc_offset_minutes: i32,
}

#[derive(Serialize)]
struct Range {
    start: String,
    end: String,
}

#[derive(Serialize)]
struct BestTime {
    start: String,
    end: String,
    minutes: i64,
    quality: &'static str,
    places: usize,
    of: usize,
}

/// Describe `model` as JSON, with places in `display_order`.
pub fn render_json(model: &ComparisonModel, display_order: &[usize]) -> serde_json::Result<String> {
    let instant = model.instant;
    let home = &model.home;
    let end = model.start_utc + jiff::SignedDuration::from_mins(model.total_minutes);
    let report = Report {
        format: FORMAT,
        time: in_utc(instant),
        home: Home {
            name: &model.home_label,
            zone: zone_name(home),
            local_time: local(home, instant),
            utc_offset_minutes: offset_minutes(home, instant),
        },
        places: display_order
            .iter()
            .map(|&index| place(model, &model.zones[index]))
            .collect(),
        range: Range {
            start: in_utc(model.start_utc),
            end: in_utc(end),
        },
        best_times: model
            .classified_windows()
            .iter()
            .map(|window| BestTime {
                start: in_utc(window.start_utc),
                end: in_utc(window.end_utc),
                minutes: window.duration_minutes,
                quality: window.tier_name(),
                places: window.zones_in_window,
                of: window.total_zones,
            })
            .collect(),
    };
    serde_json::to_string_pretty(&report)
}

fn place<'a>(model: &ComparisonModel, zone: &'a ResolvedZone) -> Place<'a> {
    let instant = model.instant;
    let handle = &zone.handle;
    let offset = offset_minutes(handle, instant);
    let location = locate_place(zone, instant);
    let sun = solar::subsolar(instant);
    let shoulder = model.session().shoulder_hours * 60;
    Place {
        name: &zone.label,
        zone: zone_name(handle),
        abbreviation: handle.abbreviation(instant),
        local_time: local(handle, instant),
        utc_offset_minutes: offset,
        minutes_from_home: offset - offset_minutes(&model.home, instant),
        status: zone.availability(instant, shoulder).name(),
        working_hours: zone.schedule.hours.to_string(),
        working_days: zone.schedule.days.to_string(),
        daylight: !solar::is_night(&sun, location.lat, location.lon),
        location: (location.placement == Placement::Geographic)
            .then(|| [location.lat, location.lon].map(degrees)),
        next_clock_change: handle
            .next_change(instant)
            .map(|(when, offset)| ClockChange {
                time: in_utc(when),
                utc_offset_minutes: offset / 60,
            }),
    }
}

/// The IANA name, which offsets other than UTC itself don't have.
fn zone_name(zone: &ZoneHandle) -> Option<&str> {
    match zone {
        ZoneHandle::Fixed(offset) if offset.seconds() == 0 => Some("UTC"),
        _ => zone.name(),
    }
}

fn offset_minutes(zone: &ZoneHandle, instant: Timestamp) -> i32 {
    zone.utc_offset_seconds(instant) / 60
}

/// Four decimals, about ten metres, without the noise of a lower precision.
fn degrees(value: f64) -> f64 {
    (value * 1e4).round() / 1e4
}

/// `2027-01-01T12:00:00Z`.
fn in_utc(instant: Timestamp) -> String {
    instant.strftime("%Y-%m-%dT%H:%M:%SZ").to_string()
}

/// `2027-01-01T07:00:00-05:00`.
fn local(zone: &ZoneHandle, instant: Timestamp) -> String {
    let offset = zone.utc_offset_seconds(instant);
    let time = zone.local_time(instant).strftime("%Y-%m-%dT%H:%M:%S");
    format!(
        "{time}{}",
        crate::core::timezones::format_utc_offset(offset)
    )
}
