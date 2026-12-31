//! A place on the user's list: a time zone with a name and working hours.

use serde::{Deserialize, Serialize};

use super::timezones::{TimezoneError, ZoneHandle, parse_zone};
use super::windows::{Weekdays, WorkWindow};

/// Regions whose zone names end in something other than a city, so the last
/// segment alone would mislead (`US/Pacific`, `Etc/GMT+5`).
const NON_CITY_REGIONS: [&str; 6] = ["Brazil", "Canada", "Chile", "Etc", "Mexico", "US"];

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
    /// Working hours in local time.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hours: Option<WorkWindow>,
    /// Days on which a shift starts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub days: Option<Weekdays>,
}

impl Place {
    /// A place named after its zone, with default hours and days.
    pub fn new(zone: impl Into<String>) -> Self {
        Self {
            name: None,
            zone: zone.into().trim().to_string(),
            hours: None,
            days: None,
        }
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
        Ok((
            self.label().to_lowercase(),
            parse_zone(&self.zone)?.identity_key(),
        ))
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
