//! A place on the user's list: a time zone with a name and working hours.

use serde::{Deserialize, Serialize};

use super::cities::{find_city, fold, search};
use super::timezones::{TimezoneError, ZoneHandle, parse_zone};
use super::windows::{Weekdays, WorkWindow};

/// Regions whose zone names end in something other than a city, so the last
/// segment alone would mislead (`US/Pacific`, `Etc/GMT+5`).
const NON_CITY_REGIONS: [&str; 6] = ["Brazil", "Canada", "Chile", "Etc", "Mexico", "US"];

/// How many colours places can have.
pub const COLORS: u8 = 10;

/// A point on the map, to a hundredth of a degree (about a kilometre).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "[f64; 2]", into = "[f64; 2]")]
pub struct Location {
    lat_hundredths: i32,
    lon_hundredths: i32,
}

impl Location {
    /// `None` when out of range.
    pub fn new(lat: f64, lon: f64) -> Option<Self> {
        let in_range = (-90.0..=90.0).contains(&lat) && (-180.0..=180.0).contains(&lon);
        in_range.then(|| Self {
            lat_hundredths: (lat * 100.0).round() as i32,
            lon_hundredths: (lon * 100.0).round() as i32,
        })
    }

    pub fn lat(self) -> f64 {
        f64::from(self.lat_hundredths) / 100.0
    }

    pub fn lon(self) -> f64 {
        f64::from(self.lon_hundredths) / 100.0
    }
}

impl TryFrom<[f64; 2]> for Location {
    type Error = String;

    fn try_from([lat, lon]: [f64; 2]) -> Result<Self, String> {
        Self::new(lat, lon).ok_or_else(|| format!("location [{lat}, {lon}] is out of range"))
    }
}

impl From<Location> for [f64; 2] {
    fn from(location: Location) -> Self {
        [location.lat(), location.lon()]
    }
}

/// One row on the user's list.
///
/// Two places may share a time zone; the name tells them apart. Unset hours and
/// days fall back to the configured defaults.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Place {
    /// Display name; derived from the zone when unset.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// IANA zone, `local`, `UTC`, or a fixed offset such as `UTC+5:30`.
    pub zone: String,
    /// `[latitude, longitude]` on the map; the zone's own position when unset.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub location: Option<Location>,
    /// Working hours in local time.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hours: Option<WorkWindow>,
    /// Days on which a shift starts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub days: Option<Weekdays>,
    /// Which of the [`COLORS`] stands for this place, from 1. Chosen when unset.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<u8>,
}

impl Place {
    /// A place named after its zone, with default hours and days.
    pub fn new(zone: impl Into<String>) -> Self {
        Self {
            name: None,
            zone: zone.into().trim().to_string(),
            location: None,
            hours: None,
            days: None,
            color: None,
        }
    }

    /// A place as typed by the user: a time zone or the full name of a city,
    /// optionally with a name of their own in front (`Mum=Naples`).
    pub fn parse(input: &str) -> Result<Self, TimezoneError> {
        let (name, target) = split_name(input);
        let mut place = if parse_zone(target).is_ok() {
            Self::new(target)
        } else if let Some(city) = find_city(target) {
            city.place()
        } else {
            let input = target.trim().to_string();
            return Err(match search(target).first() {
                Some(similar) if !input.is_empty() => TimezoneError::SimilarPlace {
                    input,
                    suggestion: similar.place().label(),
                },
                _ => TimezoneError::UnknownPlace(input),
            });
        };
        if name.is_some() {
            place.name = name.map(str::to_string);
        }
        Ok(place)
    }

    /// The name shown to the user.
    pub fn label(&self) -> String {
        if let Some(name) = &self.name {
            return name.clone();
        }
        if self.zone.eq_ignore_ascii_case("local") {
            return match iana_time_zone::get_timezone() {
                Ok(zone) => format!("{} (Local)", city_name(&zone)),
                Err(_) => "Local".to_string(),
            };
        }
        match parse_zone(&self.zone) {
            Ok(ZoneHandle::Fixed(_)) => self.zone.to_ascii_uppercase(),
            _ => city_name(&self.zone),
        }
    }

    /// Key that identifies a row: the same name in the same zone is a duplicate.
    pub fn identity(&self) -> Result<(String, String), TimezoneError> {
        Ok((fold(&self.label()), parse_zone(&self.zone)?.identity_key()))
    }
}

/// Split `Mum=Naples` into the name and what it names.
pub fn split_name(input: &str) -> (Option<&str>, &str) {
    match input.split_once('=') {
        Some((name, target)) => (Some(name.trim()).filter(|name| !name.is_empty()), target),
        None => (None, input),
    }
}

/// The city part of an IANA zone name, or the whole name where there is none.
fn city_name(zone: &str) -> String {
    match zone.split_once('/') {
        Some((region, _)) if NON_CITY_REGIONS.contains(&region) => zone.to_string(),
        _ => zone.rsplit('/').next().unwrap_or(zone).replace('_', " "),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_use_the_city_unless_the_zone_has_none() {
        for (zone, label) in [
            ("America/New_York", "New York"),
            ("America/Argentina/Buenos_Aires", "Buenos Aires"),
            ("US/Pacific", "US/Pacific"),
            ("Etc/GMT+5", "Etc/GMT+5"),
            ("utc", "UTC"),
            ("utc+5:30", "UTC+5:30"),
            ("EST", "EST"),
        ] {
            assert_eq!(Place::new(zone).label(), label);
        }
    }

    #[test]
    fn typed_places_can_be_zones_cities_or_named() {
        let mum = Place::parse(" Mum = Naples ").unwrap();
        assert_eq!(
            (mum.label().as_str(), mum.zone.as_str()),
            ("Mum", "Europe/Rome")
        );
        assert!(mum.location.unwrap().lat() < 41.0, "Naples, not Rome");
        assert_eq!(
            Place::parse("Europe/London").unwrap(),
            Place::new("Europe/London")
        );
        assert_eq!(Place::parse("UTC+5:30").unwrap(), Place::new("UTC+5:30"));
        let error = |input| Place::parse(input).unwrap_err().to_string();
        assert!(error("San Fran").ends_with("Did you mean San Francisco?"));
        assert_eq!(
            error("Mars/Olympus"),
            "unknown place or timezone: Mars/Olympus"
        );
        assert_eq!(error("Mum="), "unknown place or timezone: ");
    }

    #[test]
    fn same_zone_different_name_is_a_different_place() {
        let los_angeles = Place::new("America/Los_Angeles");
        let san_francisco = Place {
            name: Some("San Francisco".to_string()),
            ..los_angeles.clone()
        };
        assert_ne!(
            los_angeles.identity().unwrap(),
            san_francisco.identity().unwrap()
        );
    }
}
