//! Parse what the user types into the go-to box.

use jiff::civil::{Date, Time};
use jiff::{SignedDuration, Timestamp};
use thiserror::Error;

use super::timezones::ZoneHandle;

/// Why a go-to entry was rejected, phrased for the user.
#[derive(Debug, Error, Clone, Copy, PartialEq, Eq)]
pub enum GotoError {
    #[error("Try 15:30, 3pm, 15:30z, +2h or 2027-03-28 09:00")]
    Unrecognised,
    #[error("That date is too far away")]
    OutOfRange,
    #[error("That time is skipped when the clocks change")]
    Skipped,
}

/// Resolve a go-to entry to an instant, or `None` to return to the live clock.
///
/// Clock times are read in `home` on the day being viewed; a `z` or `utc` suffix
/// reads them as UTC. `+2h`, `-45m` and `+1d` are relative to `current`.
pub fn parse_goto(
    input: &str,
    current: Timestamp,
    home: &ZoneHandle,
) -> Result<Option<Timestamp>, GotoError> {
    let text = input.trim().to_ascii_lowercase();
    if matches!(text.as_str(), "" | "now" | "live") {
        return Ok(None);
    }
    if text.starts_with(['+', '-']) {
        return parse_relative(&text, current).map(Some);
    }

    let (text, zone) = match text.strip_suffix("utc").or_else(|| text.strip_suffix('z')) {
        Some(rest) => (rest.trim_end(), &ZoneHandle::UTC),
        None => (text.as_str(), home),
    };
    let viewed = zone.local_time(current);
    let (date, time) = match text.split_once([' ', 't']) {
        Some((date, time)) if date.contains('-') => (parse_date(date)?, parse_clock(time.trim())?),
        _ if text.contains('-') => (parse_date(text)?, viewed.time()),
        _ => (viewed.date(), parse_clock(text)?),
    };
    zone.instant_at(date.to_datetime(time))
        .map(Some)
        .ok_or(GotoError::Skipped)
}

/// `+2h`, `-45m`, `+1d`, `+1.5h`; a bare number means hours.
fn parse_relative(text: &str, current: Timestamp) -> Result<Timestamp, GotoError> {
    let (number, minutes_per_unit) = match text.as_bytes().last() {
        Some(b'd') => (&text[..text.len() - 1], 24.0 * 60.0),
        Some(b'h') => (&text[..text.len() - 1], 60.0),
        Some(b'm') => (&text[..text.len() - 1], 1.0),
        _ => (text, 60.0),
    };
    let number: f64 = number
        .replacen(' ', "", 1)
        .trim_end()
        .parse()
        .map_err(|_| GotoError::Unrecognised)?;
    if !number.is_finite() {
        return Err(GotoError::Unrecognised);
    }
    let seconds = (number * minutes_per_unit).round() * 60.0;
    current
        .checked_add(SignedDuration::from_secs(seconds as i64))
        .map_err(|_| GotoError::OutOfRange)
}

fn parse_date(text: &str) -> Result<Date, GotoError> {
    Date::strptime("%Y-%m-%d", text).map_err(|_| GotoError::Unrecognised)
}

/// A time of day on its own, such as `15:30` or `3pm`.
pub fn parse_time_of_day(text: &str) -> Result<Time, GotoError> {
    parse_clock(text.trim().to_ascii_lowercase().as_str())
}

/// `15:30`, `1530`, `15`, `3pm`, `3:30 pm`.
pub(super) fn parse_clock(text: &str) -> Result<Time, GotoError> {
    let (digits, meridiem) = if let Some(rest) = text.strip_suffix("am") {
        (rest.trim_end(), Some(0))
    } else if let Some(rest) = text.strip_suffix("pm") {
        (rest.trim_end(), Some(12))
    } else {
        (text, None)
    };
    if !digits.bytes().all(|b| b.is_ascii_digit() || b == b':') {
        return Err(GotoError::Unrecognised);
    }
    let (hour, minute) = match digits.split_once(':') {
        Some((hour, minute)) if minute.len() == 2 => (hour, minute),
        Some(_) => return Err(GotoError::Unrecognised),
        None if digits.len() > 2 => digits.split_at(digits.len() - 2),
        None => (digits, "0"),
    };
    let hour: i8 = hour.parse().map_err(|_| GotoError::Unrecognised)?;
    let minute: i8 = minute.parse().map_err(|_| GotoError::Unrecognised)?;
    let hour = match meridiem {
        Some(offset) if (1..=12).contains(&hour) => hour % 12 + offset,
        Some(_) => return Err(GotoError::Unrecognised),
        None => hour,
    };
    Time::new(hour, minute, 0, 0).map_err(|_| GotoError::Unrecognised)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::timezones::parse_zone;

    fn go(input: &str) -> Result<Option<String>, GotoError> {
        let current = "2027-03-27T22:10:00Z".parse().unwrap(); // Sat 22:10 in London
        let home = parse_zone("Europe/London").unwrap();
        parse_goto(input, current, &home)
            .map(|found| found.map(|t| t.strftime("%Y-%m-%d %H:%M").to_string()))
    }

    #[test]
    fn accepts_every_documented_form() {
        for (input, expected) in [
            ("15:30", "2027-03-27 15:30"),
            ("1530", "2027-03-27 15:30"),
            ("9", "2027-03-27 09:00"),
            ("3pm", "2027-03-27 15:00"),
            ("12am", "2027-03-27 00:00"),
            ("12:15 PM", "2027-03-27 12:15"),
            ("+2h", "2027-03-28 00:10"),
            ("+1.5h", "2027-03-27 23:40"),
            ("- 45m", "2027-03-27 21:25"),
            ("+1d", "2027-03-28 22:10"),
            ("+3", "2027-03-28 01:10"),
            ("2027-07-01 09:00", "2027-07-01 08:00"), // summer time
            ("2027-07-01T09:00z", "2027-07-01 09:00"),
            ("2027-07-01 9am utc", "2027-07-01 09:00"),
            ("2027-07-01", "2027-07-01 21:10"), // keeps the local time of day
        ] {
            assert_eq!(go(input), Ok(Some(expected.to_string())), "{input:?}");
        }
        for live in ["", "  ", "now", "LIVE"] {
            assert_eq!(go(live), Ok(None), "{live:?}");
        }
    }

    #[test]
    fn rejects_nonsense_without_panicking() {
        for input in [
            "25:00",
            "12:60",
            "13pm",
            "0am",
            "soon",
            "3:5",
            "2027-02-30",
            "2027-13-01 09:00",
            "+",
            "+h",
            "-é",
            "Łódź",
            "é",
            "z",
            "utc",
            ":",
            "+infh",
            "12é",
        ] {
            assert_eq!(go(input), Err(GotoError::Unrecognised), "{input:?}");
        }
        assert_eq!(go("+99999999999999999999d"), Err(GotoError::OutOfRange));
        assert_eq!(go("2027-03-28 01:30"), Err(GotoError::Skipped));
    }
}
