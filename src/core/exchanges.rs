//! Major stock exchanges and their regular trading hours.
//!
//! Hours are those of continuous trading in shares. Public holidays, half days and
//! auctions are not covered. Each has the same hours all year, in local time.

use super::place::{Location, Place};

/// A stock exchange.
#[derive(Debug, PartialEq, Eq)]
pub struct Exchange {
    /// What it is known as, such as `NYSE`.
    pub code: &'static str,
    pub city: &'static str,
    zone: &'static str,
    /// Latitude and longitude in hundredths of a degree.
    location: (i32, i32),
    /// Trading hours, Monday to Friday.
    hours: &'static str,
}

/// From west to east.
pub static EXCHANGES: [Exchange; 10] = [
    exchange(
        "NYSE",
        "New York",
        "America/New_York",
        (4071, -7401),
        "09:30-16:00",
    ),
    exchange("LSE", "London", "Europe/London", (5151, -13), "08:00-16:30"),
    exchange(
        "XETRA",
        "Frankfurt",
        "Europe/Berlin",
        (5011, 868),
        "09:00-17:30",
    ),
    exchange(
        "JSE",
        "Johannesburg",
        "Africa/Johannesburg",
        (-2620, 2805),
        "09:00-17:00",
    ),
    exchange("NSE", "Mumbai", "Asia/Kolkata", (1908, 7288), "09:15-15:30"),
    exchange(
        "HKEX",
        "Hong Kong",
        "Asia/Hong_Kong",
        (2232, 11417),
        "09:30-12:00,13:00-16:00",
    ),
    exchange(
        "SSE",
        "Shanghai",
        "Asia/Shanghai",
        (3123, 12147),
        "09:30-11:30,13:00-15:00",
    ),
    exchange("KRX", "Seoul", "Asia/Seoul", (3757, 12698), "09:00-15:30"),
    exchange(
        "TSE",
        "Tokyo",
        "Asia/Tokyo",
        (3568, 13969),
        "09:00-11:30,12:30-15:30",
    ),
    exchange(
        "ASX",
        "Sydney",
        "Australia/Sydney",
        (-3387, 15121),
        "10:00-16:00",
    ),
];

const fn exchange(
    code: &'static str,
    city: &'static str,
    zone: &'static str,
    location: (i32, i32),
    hours: &'static str,
) -> Exchange {
    Exchange {
        code,
        city,
        zone,
        location,
        hours,
    }
}

impl Exchange {
    /// The name shown to the user, such as `NYSE New York`.
    pub fn name(&self) -> String {
        format!("{} {}", self.code, self.city)
    }

    /// The exchange as a place, with its trading hours as working hours.
    pub fn place(&self) -> Place {
        let (lat, lon) = self.location;
        Place {
            name: Some(self.name()),
            location: Location::new(f64::from(lat) / 100.0, f64::from(lon) / 100.0),
            hours: self.hours.parse().ok(),
            days: "Mon-Fri".parse().ok(),
            ..Place::new(self.zone)
        }
    }
}

/// Every exchange as a place, each with a colour of its own.
pub fn places() -> Vec<Place> {
    EXCHANGES
        .iter()
        .zip(1..)
        .map(|(exchange, color)| Place {
            color: Some(color),
            ..exchange.place()
        })
        .collect()
}

/// The exchange called `name`: its code, or its code and city.
pub fn find(name: &str) -> Option<&'static Exchange> {
    let name = name.trim();
    EXCHANGES.iter().find(|exchange| {
        exchange.code.eq_ignore_ascii_case(name) || exchange.name().eq_ignore_ascii_case(name)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::timezones::parse_zone;

    #[test]
    fn every_exchange_is_complete() {
        for place in places() {
            assert!(parse_zone(&place.zone).is_ok(), "{place:?}");
            assert!(place.hours.is_some() && place.days.is_some(), "{place:?}");
            assert!(place.location.is_some(), "{place:?}");
        }
        assert_eq!(find(" nyse ").unwrap().city, "New York");
        assert_eq!(find("TSE Tokyo").unwrap().code, "TSE");
        assert_eq!(find("Tokyo"), None);
    }
}
