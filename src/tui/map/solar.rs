//! Solar geometry for the day/night terminator.
//!
//! Computes the subsolar point (the spot on Earth where the sun is directly
//! overhead) for an instant, then classifies any `(lat, lon)` as day or night
//! by the sign of the solar elevation. The approximation is NOAA's low-order
//! series — accurate to a fraction of a degree, far finer than one map cell,
//! and dependency-free.

use jiff::tz::Offset;
use jiff::{SignedDuration, Timestamp};
use std::f64::consts::PI;

use crate::tui::map::locations::wrap_lon;

/// The subsolar point for an instant: the latitude/longitude (degrees) at which
/// the sun is at the zenith.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SunPosition {
    /// Subsolar latitude in degrees (equals the solar declination).
    pub lat: f64,
    /// Subsolar longitude in degrees, normalized to `[-180, 180)`.
    pub lon: f64,
}

/// Compute the subsolar point for `instant` (NOAA low-order approximation).
pub fn subsolar(instant: Timestamp) -> SunPosition {
    let utc = Offset::UTC.to_datetime(instant);
    let day = f64::from(utc.day_of_year()); // 1..=366
    let hour =
        f64::from(utc.hour()) + f64::from(utc.minute()) / 60.0 + f64::from(utc.second()) / 3600.0;

    // Fractional year (radians).
    let gamma = 2.0 * PI / 365.0 * (day - 1.0 + (hour - 12.0) / 24.0);

    // Equation of time (minutes).
    let eqtime = 229.18
        * (0.000075 + 0.001868 * gamma.cos()
            - 0.032077 * gamma.sin()
            - 0.014615 * (2.0 * gamma).cos()
            - 0.040849 * (2.0 * gamma).sin());

    // Solar declination (radians).
    let decl = 0.006918 - 0.399912 * gamma.cos() + 0.070257 * gamma.sin()
        - 0.006758 * (2.0 * gamma).cos()
        + 0.000907 * (2.0 * gamma).sin()
        - 0.002697 * (3.0 * gamma).cos()
        + 0.001480 * (3.0 * gamma).sin();

    // The sun stands over the meridian where apparent solar time is noon.
    let utc_minutes = hour * 60.0;
    let lon = wrap_lon((720.0 - utc_minutes - eqtime) / 4.0);

    SunPosition {
        lat: decl.to_degrees(),
        lon,
    }
}

/// Cosine of the solar zenith distance at `(lat, lon)`: positive when the sun is
/// above the horizon, negative below, zero on the terminator.
pub fn zenith_cos(sun: &SunPosition, lat: f64, lon: f64) -> f64 {
    let sslat = sun.lat.to_radians();
    let latr = lat.to_radians();
    let dlon = (lon - sun.lon).to_radians();
    latr.sin() * sslat.sin() + latr.cos() * sslat.cos() * dlon.cos()
}

/// Whether `(lat, lon)` is on the night side of the terminator for this instant.
pub fn is_night(sun: &SunPosition, lat: f64, lon: f64) -> bool {
    zenith_cos(sun, lat, lon) < 0.0
}

/// How light it is, from 0 (night) to 1 (day), fading over twilight.
pub fn daylight(sun: &SunPosition, lat: f64, lon: f64) -> f64 {
    let t = ((zenith_cos(sun, lat, lon) + 0.1) / 0.2).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// What the sun does on one day at one place.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SunDay {
    /// Times of sunrise and sunset, good to a couple of minutes.
    RisesAndSets(Timestamp, Timestamp),
    AlwaysUp,
    AlwaysDown,
}

/// Sunrise and sunset on the local day whose middle is near `noon`.
pub fn sun_day(noon: Timestamp, lat: f64, lon: f64) -> SunDay {
    /// Altitude of the sun's centre when its edge touches the horizon.
    const HORIZON: f64 = -0.833;
    const SECONDS_PER_DEGREE: f64 = 240.0;
    let sun = subsolar(noon);
    let (lat, declination) = (lat.to_radians(), sun.lat.to_radians());
    let cos_half_day = (HORIZON.to_radians().sin() - lat.sin() * declination.sin())
        / (lat.cos() * declination.cos());
    if cos_half_day <= -1.0 {
        return SunDay::AlwaysUp;
    }
    if cos_half_day >= 1.0 {
        return SunDay::AlwaysDown;
    }
    let highest = wrap_lon(sun.lon - lon) * SECONDS_PER_DEGREE;
    let half_day = cos_half_day.acos().to_degrees() * SECONDS_PER_DEGREE;
    let at = |seconds: f64| noon + SignedDuration::from_secs(seconds as i64);
    SunDay::RisesAndSets(at(highest - half_day), at(highest + half_day))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(y: i16, m: i8, d: i8, h: i8) -> Timestamp {
        Offset::UTC
            .to_timestamp(jiff::civil::date(y, m, d).at(h, 0, 0, 0))
            .unwrap()
    }

    #[test]
    fn subsolar_latitude_tracks_the_seasons() {
        // Solstices: sun overhead near the tropics (±23.44°).
        assert!((subsolar(at(2026, 6, 21, 12)).lat - 23.44).abs() < 1.0);
        assert!((subsolar(at(2026, 12, 21, 12)).lat + 23.44).abs() < 1.0);
        // Equinox: sun over the equator.
        assert!(subsolar(at(2026, 3, 20, 12)).lat.abs() < 2.0);
    }

    #[test]
    fn subsolar_longitude_follows_utc() {
        // At 12:00 UTC the sun is near the prime meridian.
        assert!(subsolar(at(2026, 3, 20, 12)).lon.abs() < 5.0);
        // At 00:00 UTC it is near the antimeridian.
        assert!(subsolar(at(2026, 3, 20, 0)).lon.abs() > 175.0);
    }

    #[test]
    fn noon_greenwich_is_day_antimeridian_is_night() {
        let sun = subsolar(at(2026, 3, 20, 12));
        assert!(!is_night(&sun, 0.0, 0.0), "Greenwich at solar noon is day");
        assert!(
            is_night(&sun, 0.0, 180.0),
            "antimeridian at UTC noon is night"
        );
    }

    #[test]
    fn terminator_separates_day_from_night() {
        let sun = subsolar(at(2026, 6, 21, 12));
        // 90° of longitude east of the subsolar meridian on the equator is
        // right at sunrise/sunset — zenith cosine near zero.
        let c = zenith_cos(&sun, 0.0, sun.lon + 90.0);
        assert!(c.abs() < 0.15, "expected near-terminator, got {c}");
    }

    #[test]
    fn sunrise_and_sunset_match_published_times() {
        let minutes_off = |got: Timestamp, expected: &str| {
            let expected: Timestamp = expected.parse().unwrap();
            got.duration_since(expected).as_mins().abs()
        };
        for (noon, lat, lon, rise, set) in [
            // London, 21 June 2026: 04:43 and 21:21 BST.
            (
                at(2026, 6, 21, 11),
                51.51,
                -0.13,
                "2026-06-21T03:43:00Z",
                "2026-06-21T20:21:00Z",
            ),
            // Sydney, 21 December 2026: 05:41 and 20:05 AEDT.
            (
                at(2026, 12, 21, 1),
                -33.87,
                151.21,
                "2026-12-20T18:41:00Z",
                "2026-12-21T09:05:00Z",
            ),
        ] {
            let SunDay::RisesAndSets(sunrise, sunset) = sun_day(noon, lat, lon) else {
                panic!("the sun rises at {lat}");
            };
            assert!(
                minutes_off(sunrise, rise) <= 3,
                "{sunrise} is not near {rise}"
            );
            assert!(minutes_off(sunset, set) <= 3, "{sunset} is not near {set}");
        }
        assert_eq!(sun_day(at(2026, 6, 21, 11), 69.65, 18.96), SunDay::AlwaysUp);
        assert_eq!(
            sun_day(at(2026, 12, 21, 11), 69.65, 18.96),
            SunDay::AlwaysDown
        );
    }
}
