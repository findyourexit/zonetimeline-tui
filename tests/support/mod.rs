#![allow(dead_code)] // Each test binary uses a different subset.

use chrono::{TimeZone, Utc};
use zonetimeline_tui::core::model::{ComparisonModel, SessionConfig};
use zonetimeline_tui::core::place::Place;
use zonetimeline_tui::tui::state::AppState;

/// Wednesday 1 April 2026, 12:30 UTC.
pub fn fixed_now() -> chrono::DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 4, 1, 12, 30, 0).unwrap()
}

pub fn places(zones: &[&str]) -> Vec<Place> {
    zones.iter().map(|zone| Place::new(*zone)).collect()
}

/// London and New York, with home pinned to UTC so results don't depend on the host.
pub fn fixture_session() -> SessionConfig {
    session_with(&["Europe/London", "America/New_York"])
}

pub fn session_with(zones: &[&str]) -> SessionConfig {
    SessionConfig {
        places: places(zones),
        home: Some(Place::new("UTC")),
        ..Default::default()
    }
}

pub fn state_at(session: SessionConfig, now: chrono::DateTime<Utc>) -> AppState {
    let instant = session.pinned_start(now).unwrap_or(now);
    AppState::new(ComparisonModel::build(session, instant).unwrap(), now)
}

/// Give the place in `zone` its own working hours.
pub fn set_hours(session: &mut SessionConfig, zone: &str, hours: &str) {
    let place = session
        .places
        .iter_mut()
        .find(|place| place.zone == zone)
        .expect("place is on the list");
    place.hours = Some(hours.parse().unwrap());
}
