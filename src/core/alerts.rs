//! Alerts: what the user types, how they are saved, and when they go off.

use std::fmt;
use std::str::FromStr;

use jiff::civil::Time;
use jiff::{SignedDuration, Timestamp};
use serde::{Deserialize, Serialize};
use thiserror::Error;

use super::cities::fold;
use super::exchanges::{self, Exchange};
use super::goto::parse_clock;
use super::model::ClockFormat;
use super::place::Place;
use super::timezones::{TimezoneError, parse_zone};
use super::windows::{Availability, Schedule};

/// Longest timer.
const MAX_TIMER_MINUTES: i64 = 7 * 24 * 60;

/// Why an alert was rejected, phrased for the user.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum AlertError {
    #[error("Try 9am Tokyo, open New York, close NYSE or in 25m")]
    Unrecognised,
    #[error("A timer can last from a minute to a week")]
    TimerLength,
    #[error(transparent)]
    Place(#[from] TimezoneError),
}

/// What an alert waits for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event {
    /// A time of day.
    Daily(Time),
    /// The start of working or trading hours, after a break too.
    Opens,
    /// The end of them, or the start of a break.
    Closes,
}

/// Where an alert waits for it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    Place(Place),
    Exchange(&'static Exchange),
}

impl Target {
    fn label(&self) -> String {
        match self {
            Self::Place(place) => place.label(),
            Self::Exchange(exchange) => exchange.name(),
        }
    }

    /// The place itself, with its hours and days if it is an exchange.
    pub fn place(&self) -> Place {
        match self {
            Self::Place(place) => place.clone(),
            Self::Exchange(exchange) => exchange.place(),
        }
    }
}

/// An alert that goes off every time something happens. Written `09:00 Tokyo=Asia/Tokyo`,
/// `open London=Europe/London` or `close NYSE`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Alert {
    pub event: Event,
    pub target: Target,
}

/// What the user asked for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Request {
    Alert(Alert),
    /// A one-off timer of some minutes.
    Timer(i64),
}

impl Alert {
    /// What it waits for, such as `09:00 in Tokyo` or `NYSE New York closes`.
    pub fn describe(&self, clock: ClockFormat) -> String {
        let name = self.target.label();
        let is_exchange = matches!(self.target, Target::Exchange(_));
        match self.event {
            Event::Daily(time) => format!("{} in {name}", clock.time(time)),
            Event::Opens if is_exchange => format!("{name} opens"),
            Event::Closes if is_exchange => format!("{name} closes"),
            Event::Opens => format!("Work starts in {name}"),
            Event::Closes => format!("Work stops in {name}"),
        }
    }

    /// Whether it goes off in the minute that begins at `minute`. `schedule` holds the
    /// hours of its target.
    pub fn is_due(&self, minute: Timestamp, schedule: &Schedule) -> bool {
        let Ok(zone) = parse_zone(&self.target.place().zone) else {
            return false;
        };
        let local = zone.local_time(minute);
        let is_open =
            |instant| schedule.availability(zone.local_time(instant), 0) == Availability::Core;
        let before = minute - SignedDuration::from_mins(1);
        match self.event {
            // When clocks go back the same time comes round twice; once is enough.
            Event::Daily(time) => {
                (local.hour(), local.minute()) == (time.hour(), time.minute())
                    && zone.instant_at(local) == Some(minute)
            }
            Event::Opens => is_open(minute) && !is_open(before),
            Event::Closes => !is_open(minute) && is_open(before),
        }
    }
}

impl fmt::Display for Alert {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.event {
            Event::Daily(time) => write!(f, "{:02}:{:02} ", time.hour(), time.minute())?,
            Event::Opens => f.write_str("open ")?,
            Event::Closes => f.write_str("close ")?,
        }
        match &self.target {
            Target::Exchange(exchange) => f.write_str(exchange.code),
            // The first = ends the name.
            Target::Place(place) => {
                write!(f, "{}={}", place.label().replace('=', "-"), place.zone)
            }
        }
    }
}

impl From<Alert> for String {
    fn from(alert: Alert) -> Self {
        alert.to_string()
    }
}

impl TryFrom<String> for Alert {
    type Error = AlertError;

    fn try_from(text: String) -> Result<Self, AlertError> {
        text.parse()
    }
}

impl FromStr for Alert {
    type Err = AlertError;

    fn from_str(text: &str) -> Result<Self, AlertError> {
        match parse_request(text, &[], None)? {
            Request::Alert(alert) => Ok(alert),
            Request::Timer(_) => Err(AlertError::Unrecognised),
        }
    }
}

/// Read what the user typed. Names are looked up in `places` first, and `selected` is
/// meant where there is no name.
pub fn parse_request(
    input: &str,
    places: &[Place],
    selected: Option<&Place>,
) -> Result<Request, AlertError> {
    let text = input.trim();
    let (first, rest) = text.split_once(char::is_whitespace).unwrap_or((text, ""));
    let (first, rest) = (first.to_ascii_lowercase(), rest.trim());
    if let Some(minutes) = if first == "in" {
        // A bare number means minutes.
        rest.parse().ok().or_else(|| parse_length(rest))
    } else {
        parse_length(text)
    } {
        return if (1..=MAX_TIMER_MINUTES).contains(&minutes) {
            Ok(Request::Timer(minutes))
        } else {
            Err(AlertError::TimerLength)
        };
    }
    let (event, name) = match first.as_str() {
        "open" | "opens" => (Event::Opens, rest),
        "close" | "closes" => (Event::Closes, rest),
        _ => {
            // `9 am Tokyo` has a space within the time.
            let (word, after) = rest.split_once(char::is_whitespace).unwrap_or((rest, ""));
            let (time, name) = if matches!(word.to_ascii_lowercase().as_str(), "am" | "pm") {
                (first + &word.to_ascii_lowercase(), after.trim())
            } else {
                (first, rest)
            };
            let time = parse_clock(&time).map_err(|_| AlertError::Unrecognised)?;
            (Event::Daily(time), name.strip_prefix("in ").unwrap_or(name))
        }
    };
    let target = find_target(name, places, selected)?;
    Ok(Request::Alert(Alert { event, target }))
}

fn find_target(
    name: &str,
    places: &[Place],
    selected: Option<&Place>,
) -> Result<Target, AlertError> {
    // Hours are looked up when they are needed, as they may change.
    let only_name_and_zone = |place: &Place| {
        let exchange = place.name.as_deref().and_then(exchanges::find);
        exchange.map_or_else(
            || {
                Target::Place(Place {
                    name: Some(place.label()),
                    ..Place::new(&place.zone)
                })
            },
            Target::Exchange,
        )
    };
    if name.is_empty() {
        return selected
            .map(only_name_and_zone)
            .ok_or(AlertError::Unrecognised);
    }
    if name.contains('=') {
        return Ok(Target::Place(Place::parse(name)?));
    }
    let wanted = fold(name);
    if let Some(place) = places.iter().find(|place| fold(&place.label()) == wanted) {
        return Ok(only_name_and_zone(place));
    }
    if let Some(exchange) = exchanges::find(name) {
        return Ok(Target::Exchange(exchange));
    }
    if let Some(place) = places
        .iter()
        .find(|place| fold(&place.label()).starts_with(&wanted))
    {
        return Ok(only_name_and_zone(place));
    }
    Ok(only_name_and_zone(&Place::parse(name)?))
}

/// Minutes in `25m`, `2h` or `1h30m`.
fn parse_length(text: &str) -> Option<i64> {
    let text = text.to_ascii_lowercase().replace(' ', "");
    let (hours, minutes) = match text.split_once('h') {
        Some((hours, "")) => (hours, "0"),
        Some((hours, minutes)) => (hours, minutes.strip_suffix('m').unwrap_or(minutes)),
        None => ("0", text.strip_suffix('m')?),
    };
    let number = |text: &str| -> Option<i64> {
        let is_number = text.bytes().all(|b| b.is_ascii_digit());
        is_number.then(|| text.parse().ok()).flatten()
    };
    number(hours)?
        .checked_mul(60)?
        .checked_add(number(minutes)?)
}

/// A length of time, e.g. `45m`, `2h15m`, `3d4h`.
pub fn format_length(minutes: i64) -> String {
    let parts = [
        (minutes / 1440, 'd'),
        (minutes / 60 % 24, 'h'),
        (minutes % 60, 'm'),
    ];
    let text: String = parts
        .iter()
        .filter(|(value, _)| *value > 0)
        .map(|(value, unit)| format!("{value}{unit}"))
        .collect();
    if text.is_empty() {
        "0m".to_string()
    } else {
        text
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request(input: &str) -> Result<String, String> {
        let mut mum = Place::new("Europe/Rome");
        mum.name = Some("Mum".to_string());
        let places = [Place::new("Asia/Tokyo"), mum];
        match parse_request(input, &places, places.first()) {
            Ok(Request::Alert(alert)) => Ok(alert.to_string()),
            Ok(Request::Timer(minutes)) => Ok(format!("timer {minutes}")),
            Err(error) => Err(error.to_string()),
        }
    }

    #[test]
    fn accepts_what_people_type() {
        for (input, expected) in [
            ("9am tokyo", "09:00 Tokyo=Asia/Tokyo"),
            ("9 AM Tokyo", "09:00 Tokyo=Asia/Tokyo"),
            ("17:30 in mum", "17:30 Mum=Europe/Rome"),
            ("9", "09:00 Tokyo=Asia/Tokyo"),
            ("open", "open Tokyo=Asia/Tokyo"),
            ("Open mum", "open Mum=Europe/Rome"),
            ("closes nyse", "close NYSE"),
            ("open NYSE New York", "open NYSE"),
            ("open new york", "open New York=America/New_York"),
            ("8:15 Boss=Lima", "08:15 Boss=America/Lima"),
            ("in 25m", "timer 25"),
            ("in 90", "timer 90"),
            ("1h30m", "timer 90"),
            ("in 2h 5m", "timer 125"),
            ("2h", "timer 120"),
        ] {
            assert_eq!(request(input), Ok(expected.to_string()), "{input:?}");
        }
    }

    #[test]
    fn rejects_nonsense_without_panicking() {
        for input in [
            "",
            "soon",
            "25:00 tokyo",
            "9am nowhere at all",
            "in",
            "in 0m",
            "in 9999h",
            "h",
            "m",
            "é",
            "-5m",
            "in -5",
            "open nowhere at all",
            "99999999999999999999h",
            "in tokyo",
        ] {
            assert!(request(input).is_err(), "{input:?}");
        }
    }

    #[test]
    fn saved_alerts_read_back_the_same() {
        for text in [
            "09:00 Tokyo=Asia/Tokyo",
            "open Mum=Europe/Rome",
            "close NYSE",
            "23:59 UTC+5:30=UTC+5:30",
        ] {
            let alert: Alert = text.parse().unwrap();
            assert_eq!(alert.to_string(), text);
        }
        assert!("in 25m".parse::<Alert>().is_err(), "timers are not saved");
    }

    fn due(alert: &str, hours: &str, minute: &str) -> bool {
        let schedule = Schedule {
            hours: hours.parse().unwrap(),
            days: "Mon-Fri".parse().unwrap(),
        };
        let alert: Alert = alert.parse().unwrap();
        alert.is_due(minute.parse().unwrap(), &schedule)
    }

    #[test]
    fn opening_and_closing_follow_the_hours() {
        let hours = "09:00-11:30,12:30-15:30";
        let (open, close) = ("open TSE", "close TSE");
        // Friday 8 January 2027; Tokyo is nine hours ahead.
        for (alert, minute, expected) in [
            (open, "2027-01-08T00:00:00Z", true),
            (open, "2027-01-08T00:01:00Z", false),
            (close, "2027-01-08T02:30:00Z", true), // lunch
            (open, "2027-01-08T03:30:00Z", true),
            (close, "2027-01-08T06:30:00Z", true),
            (close, "2027-01-08T06:29:00Z", false),
            (open, "2027-01-09T00:00:00Z", false), // Saturday
        ] {
            assert_eq!(due(alert, hours, minute), expected, "{alert} {minute}");
        }
    }

    #[test]
    fn a_time_that_comes_twice_rings_once() {
        // Clocks in London go back from 02:00 to 01:00 on 31 October 2027.
        let alert = "01:30 London=Europe/London";
        assert!(due(alert, "09:00-17:00", "2027-10-31T00:30:00Z"));
        assert!(!due(alert, "09:00-17:00", "2027-10-31T01:30:00Z"));
        assert!(due(alert, "09:00-17:00", "2027-11-01T01:30:00Z"));
    }
}
