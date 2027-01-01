//! Resolve a zone to a point on the map.
//!
//! A place with its own location is drawn there. Otherwise named IANA zones look up their representative coordinate in the vendored
//! [`ZONE_COORDS`] table. Fixed-offset zones (and the rare named zone missing
//! from the table) have no real location, so they are placed on the equator at
//! the longitude matching their current UTC offset (15° per hour) and tagged
//! [`Placement::Offset`] so the renderer can mark them distinctly.

use jiff::Timestamp;

use crate::core::model::ResolvedZone;
use crate::core::timezones::ZoneHandle;
use crate::tui::map::zone_coords::ZONE_COORDS;

/// Normalize a longitude into `[-180, 180)`.
pub fn wrap_lon(lon: f64) -> f64 {
    let wrapped = (lon + 180.0).rem_euclid(360.0) - 180.0;
    // `rem_euclid` can round up to exactly 360 for tiny negative input.
    if wrapped >= 180.0 { -180.0 } else { wrapped }
}

/// How a zone's map position was derived.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Placement {
    /// A real geographic coordinate.
    Geographic,
    /// A synthetic equator position derived from the zone's UTC offset.
    Offset,
}

/// A resolved map position for a zone.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ZoneLocation {
    pub lat: f64,
    pub lon: f64,
    pub placement: Placement,
}

/// Where to draw `zone`: its own location if it has one, else its time zone's.
pub fn locate_place(zone: &ResolvedZone, now_utc: Timestamp) -> ZoneLocation {
    match zone.place.location {
        Some(location) => ZoneLocation {
            lat: location.lat(),
            lon: location.lon(),
            placement: Placement::Geographic,
        },
        None => locate(&zone.handle, now_utc),
    }
}

/// Resolve a zone handle to a map position at `now_utc` (needed for the offset
/// fallback, whose longitude follows the zone's DST-aware offset).
pub fn locate(handle: &ZoneHandle, now_utc: Timestamp) -> ZoneLocation {
    if let Some(name) = handle.name()
        && let Ok(idx) = ZONE_COORDS.binary_search_by(|(candidate, _, _)| (*candidate).cmp(name))
    {
        let (_, lat, lon) = ZONE_COORDS[idx];
        return ZoneLocation {
            lat: lat as f64,
            lon: lon as f64,
            placement: Placement::Geographic,
        };
    }

    // Fixed offset, or a named zone absent from the table: place on the equator
    // at the longitude matching the current UTC offset (15°/hour = 1°/240s).
    let offset_secs = handle.utc_offset_seconds(now_utc) as f64;
    ZoneLocation {
        lat: 0.0,
        lon: wrap_lon(offset_secs / 240.0),
        placement: Placement::Offset,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::timezones::parse_zone;

    fn now() -> Timestamp {
        "2026-07-28T12:00:00Z".parse().unwrap()
    }

    #[test]
    fn named_zone_resolves_to_a_real_coordinate() {
        let loc = locate(&parse_zone("America/New_York").unwrap(), now());
        assert_eq!(loc.placement, Placement::Geographic);
        assert!((loc.lat - 40.71).abs() < 0.1);
        assert!((loc.lon + 74.0).abs() < 0.1);
    }

    #[test]
    fn utc_lands_on_the_prime_meridian_equator() {
        let loc = locate(&parse_zone("UTC").unwrap(), now());
        assert_eq!(loc.placement, Placement::Offset);
        assert!(loc.lat.abs() < 1e-9);
        assert!(loc.lon.abs() < 1e-9);
    }

    #[test]
    fn fixed_offset_lands_at_its_offset_longitude() {
        let loc = locate(&parse_zone("UTC+5:30").unwrap(), now());
        assert_eq!(loc.placement, Placement::Offset);
        assert!(loc.lat.abs() < 1e-9);
        // 5.5 hours × 15° = 82.5°E.
        assert!((loc.lon - 82.5).abs() < 0.01, "got {}", loc.lon);
    }

    #[test]
    fn every_named_place_has_a_real_coordinate() {
        // Names that describe a time standard rather than a place.
        let standards = [
            "CET",
            "CST6CDT",
            "EET",
            "EST",
            "EST5EDT",
            "GMT",
            "GMT+0",
            "GMT-0",
            "GMT0",
            "Greenwich",
            "HST",
            "MET",
            "MST",
            "MST7MDT",
            "PST8PDT",
            "UCT",
            "UTC",
            "Universal",
            "WET",
            "Zulu",
        ];
        let unplaced: Vec<&str> = crate::core::timezones::all_timezones()
            .iter()
            .map(String::as_str)
            .filter(|name| locate(&parse_zone(name).unwrap(), now()).placement == Placement::Offset)
            .filter(|name| !name.starts_with("Etc/") && !standards.contains(name))
            .collect();
        assert!(unplaced.is_empty(), "no coordinate for {unplaced:?}");
    }

    #[test]
    fn iceland_is_not_placed_at_its_link_target_in_africa() {
        let loc = locate(&parse_zone("Iceland").unwrap(), now());
        assert!(loc.lat > 60.0, "got {}", loc.lat);
    }

    #[test]
    fn every_vendored_coordinate_is_in_range() {
        for (name, lat, lon) in ZONE_COORDS {
            assert!((-90.0..=90.0).contains(&(*lat as f64)), "{name} lat {lat}");
            assert!(
                (-180.0..=180.0).contains(&(*lon as f64)),
                "{name} lon {lon}"
            );
        }
    }
}
