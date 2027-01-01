//! Timezone parsing, resolution, and display utilities.
//!
//! Accepts IANA names (`America/New_York`), the special token `local`,
//! bare `UTC`/`GMT`, and UTC-offset strings like `UTC+5:30` or `GMT-4`.

use std::sync::OnceLock;

use jiff::civil::DateTime;
use jiff::tz::{AmbiguousOffset, Offset, TimeZone};
use jiff::{SignedDuration, Timestamp, ZonedDateTime};
use thiserror::Error;

/// An opaque handle to a resolved timezone — either an IANA name or a fixed offset.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ZoneHandle {
    /// A named IANA timezone (e.g. `America/New_York`). DST-aware.
    Named(TimeZone),
    /// A fixed UTC offset (e.g. `UTC+5:30`). No DST transitions.
    Fixed(Offset),
}

/// Errors produced when a timezone string cannot be resolved.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum TimezoneError {
    #[error("unknown timezone: {0}")]
    Unknown(String),
    #[error("unknown place or timezone: {0}")]
    UnknownPlace(String),
    #[error("unknown place or timezone: {input}. Did you mean {suggestion}?")]
    SimilarPlace { input: String, suggestion: String },
}

impl ZoneHandle {
    /// Coordinated Universal Time.
    pub const UTC: Self = Self::Fixed(Offset::UTC);

    /// Return a deduplication key that is stable across input aliases.
    ///
    /// Named zones key on the IANA identifier; fixed offsets key on their
    /// seconds-east-of-UTC value so that e.g. `UTC+0` and `GMT` collapse.
    pub fn identity_key(&self) -> String {
        match self {
            Self::Named(tz) => format!("named:{}", tz.iana_name().unwrap_or_default()),
            Self::Fixed(offset) => format!("fixed:{}", offset.seconds()),
        }
    }

    /// The IANA name, or `None` for a fixed offset.
    pub fn name(&self) -> Option<&str> {
        match self {
            Self::Named(tz) => tz.iana_name(),
            Self::Fixed(_) => None,
        }
    }

    /// Derive a human-friendly label from the raw input string.
    ///
    /// `"local"` resolves to `"<IANA name> (Local)"`, UTC-offset inputs are
    /// uppercased, and IANA region/city strings are passed through as-is.
    pub fn display_label(input: &str) -> String {
        let trimmed = input.trim();
        if trimmed.eq_ignore_ascii_case("utc") || trimmed.eq_ignore_ascii_case("gmt") {
            return trimmed.to_ascii_uppercase();
        }
        if trimmed.eq_ignore_ascii_case("local") {
            // Resolve the actual IANA timezone name and append "(Local)" suffix
            if let Ok(name) = iana_time_zone::get_timezone() {
                return format!("{name} (Local)");
            }
            // Fallback if IANA resolution fails
            return "Local Timezone".to_string();
        }
        if has_utc_prefix(trimmed) {
            return trimmed.to_ascii_uppercase();
        }
        trimmed.to_string()
    }

    /// What clocks here read at `instant`.
    pub fn local_time(&self, instant: Timestamp) -> DateTime {
        self.offset(instant).to_datetime(instant)
    }

    /// The instant at which clocks here read `local`: the first of the two when
    /// clocks go back, `None` when they skip it.
    pub fn instant_at(&self, local: DateTime) -> Option<Timestamp> {
        let offset = match self {
            Self::Named(tz) => match tz.to_ambiguous_timestamp(local).offset() {
                AmbiguousOffset::Unambiguous { offset } => offset,
                AmbiguousOffset::Fold { before, .. } => before,
                AmbiguousOffset::Gap { .. } => return None,
            },
            Self::Fixed(offset) => *offset,
        };
        offset.to_timestamp(local).ok()
    }

    /// The calendar day containing `instant` here, as `[start, end)`. Lasts 23 or
    /// 25 hours when the clocks change.
    pub fn day_containing(&self, instant: Timestamp) -> (Timestamp, Timestamp) {
        let tz = match self {
            Self::Named(tz) => tz.clone(),
            Self::Fixed(offset) => TimeZone::fixed(*offset),
        };
        let now = ZonedDateTime::new(instant, tz);
        let start = now.start_of_day().map_or(instant, |day| day.timestamp());
        let end = now
            .tomorrow()
            .and_then(|next| next.start_of_day())
            .map_or_else(
                |_| start + SignedDuration::from_hours(24),
                |day| day.timestamp(),
            );
        (start, end)
    }

    /// UTC offset in seconds at `instant` (positive = east of UTC).
    pub fn utc_offset_seconds(&self, instant: Timestamp) -> i32 {
        self.offset(instant).seconds()
    }

    /// Short name of the time in use at `instant`, such as `EST`. `None` where there
    /// is only a number.
    pub fn abbreviation(&self, instant: Timestamp) -> Option<String> {
        match self {
            Self::Named(tz) => Some(tz.to_offset_info(instant).abbreviation().to_string())
                .filter(|name| name.starts_with(char::is_alphabetic)),
            Self::Fixed(offset) => (*offset == Offset::UTC).then(|| "UTC".to_string()),
        }
    }

    /// The next time clocks here change after `instant`, and the UTC offset in
    /// seconds from then on.
    pub fn next_change(&self, instant: Timestamp) -> Option<(Timestamp, i32)> {
        let Self::Named(tz) = self else {
            return None;
        };
        let current = self.utc_offset_seconds(instant);
        // Some transitions only rename the time, so look a few ahead.
        tz.following(instant)
            .take(4)
            .map(|change| (change.timestamp(), change.offset().seconds()))
            .find(|(_, offset)| *offset != current)
    }

    /// The next time the difference between clocks here and in `other` changes, and
    /// that difference in seconds from then on. Looks a little over a year ahead.
    pub fn next_gap_change(&self, other: &Self, instant: Timestamp) -> Option<(Timestamp, i32)> {
        const HORIZON: SignedDuration = SignedDuration::from_hours(400 * 24);
        let gap = |at| self.utc_offset_seconds(at) - other.utc_offset_seconds(at);
        let current = gap(instant);
        let mut from = instant;
        loop {
            // Where both change together the gap stays, so keep looking.
            let changes = [self, other].map(|zone| zone.next_change(from));
            let (when, _) = changes.into_iter().flatten().min()?;
            if when.duration_since(instant) > HORIZON {
                return None;
            }
            if gap(when) != current {
                return Some((when, gap(when)));
            }
            from = when;
        }
    }

    fn offset(&self, instant: Timestamp) -> Offset {
        match self {
            Self::Named(tz) => tz.to_offset(instant),
            Self::Fixed(offset) => *offset,
        }
    }
}

/// Parse a user-supplied timezone string into a [`ZoneHandle`].
///
/// Accepted formats:
/// - `"local"` — system timezone (IANA lookup, fixed-offset fallback)
/// - `"UTC"` / `"GMT"` — zero offset
/// - `"UTC+5:30"`, `"GMT-4"` — explicit offset
/// - Any valid IANA name (e.g. `"Europe/London"`)
pub fn parse_zone(input: &str) -> Result<ZoneHandle, TimezoneError> {
    let trimmed = input.trim();

    if trimmed.eq_ignore_ascii_case("local") {
        if let Ok(name) = iana_time_zone::get_timezone()
            && let Some(tz) = named_zone(&name)
        {
            return Ok(ZoneHandle::Named(tz));
        }

        return Ok(ZoneHandle::Fixed(
            TimeZone::system().to_offset(Timestamp::now()),
        ));
    }

    if trimmed.eq_ignore_ascii_case("utc") || trimmed.eq_ignore_ascii_case("gmt") {
        return Ok(ZoneHandle::UTC);
    }

    if has_utc_prefix(trimmed) {
        let prefix_len = 3;
        return match (
            parse_utc_offset(&trimmed[prefix_len..], trimmed),
            named_zone(trimmed),
        ) {
            (Ok(offset), _) => Ok(ZoneHandle::Fixed(offset)),
            // `GMT0` is a zone name, not an offset.
            (Err(_), Some(tz)) => Ok(ZoneHandle::Named(tz)),
            (Err(error), None) => Err(error),
        };
    }

    named_zone(trimmed)
        .map(ZoneHandle::Named)
        .ok_or_else(|| TimezoneError::Unknown(trimmed.to_string()))
}

/// Look up an IANA zone. Names are case-sensitive, so that `japan` can mean the
/// country rather than the old zone `Japan`.
fn named_zone(name: &str) -> Option<TimeZone> {
    all_timezones()
        .binary_search_by(|known| known.as_str().cmp(name))
        .ok()?;
    TimeZone::get(name).ok()
}

/// Every known IANA timezone name, in byte order.
pub fn all_timezones() -> &'static [String] {
    static NAMES: OnceLock<Vec<String>> = OnceLock::new();
    NAMES.get_or_init(|| {
        let mut names: Vec<String> = jiff::tz::db()
            .available()
            .map(|name| name.as_str().to_string())
            .filter(|name| name != "Factory") // a placeholder for an unset clock
            .collect();
        names.sort_unstable();
        names
    })
}

/// Check if a string starts with a `UTC` or `GMT` prefix followed by more characters.
fn has_utc_prefix(input: &str) -> bool {
    input.len() > 3
        && input.get(..3).is_some_and(|prefix| {
            prefix.eq_ignore_ascii_case("utc") || prefix.eq_ignore_ascii_case("gmt")
        })
}

/// Format a UTC offset in seconds as `±HH:MM` (e.g., `+10:00`, `-04:00`, `+00:00`).
pub fn format_utc_offset(offset_seconds: i32) -> String {
    let sign = if offset_seconds < 0 { '-' } else { '+' };
    let abs = offset_seconds.unsigned_abs();
    let hours = abs / 3600;
    let minutes = (abs % 3600) / 60;
    format!("{sign}{hours:02}:{minutes:02}")
}

/// Format a UTC offset in seconds as a short label: `UTC+N` or `UTC+N:MM`.
/// Examples: `UTC+0`, `UTC+10`, `UTC-4`, `UTC+5:30`.
pub fn format_utc_offset_short(offset_seconds: i32) -> String {
    let sign = if offset_seconds < 0 { '-' } else { '+' };
    let abs = offset_seconds.unsigned_abs();
    let hours = abs / 3600;
    let minutes = (abs % 3600) / 60;
    if minutes == 0 {
        format!("UTC{sign}{hours}")
    } else {
        format!("UTC{sign}{hours}:{minutes:02}")
    }
}

/// Parse the numeric portion of a `UTC±H[:MM]` string into an [`Offset`].
fn parse_utc_offset(input: &str, whole: &str) -> Result<Offset, TimezoneError> {
    let Some(sign) = input.chars().next() else {
        return Err(TimezoneError::Unknown(whole.to_string()));
    };
    if sign != '+' && sign != '-' {
        return Err(TimezoneError::Unknown(whole.to_string()));
    }

    let rest = &input[1..];
    let (hours, minutes) = if let Some((hours, minutes)) = rest.split_once(':') {
        (hours, minutes)
    } else if rest.len() > 2 {
        rest.split_at_checked(2)
            .ok_or_else(|| TimezoneError::Unknown(whole.to_string()))?
    } else {
        (rest, "0")
    };

    let Ok(hours) = hours.parse::<i32>() else {
        return Err(TimezoneError::Unknown(whole.to_string()));
    };
    let Ok(minutes) = minutes.parse::<i32>() else {
        return Err(TimezoneError::Unknown(whole.to_string()));
    };

    if hours > 23 || minutes > 59 {
        return Err(TimezoneError::Unknown(whole.to_string()));
    }

    let seconds = hours * 3600 + minutes * 60;
    let seconds = if sign == '-' { -seconds } else { seconds };

    Offset::from_seconds(seconds).map_err(|_| TimezoneError::Unknown(whole.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_listed_zone_can_be_used() {
        for name in all_timezones() {
            assert!(parse_zone(name).is_ok(), "{name}");
        }
    }

    #[test]
    fn recent_rule_changes_are_known() {
        // All three stopped changing their clocks, or changed offset, in 2026.
        for (zone, hours) in [
            ("America/Vancouver", -7),
            ("America/Edmonton", -6),
            ("Africa/Casablanca", 0),
        ] {
            let offset = parse_zone(zone)
                .unwrap()
                .utc_offset_seconds("2027-01-01T12:00:00Z".parse().unwrap());
            assert_eq!(offset, hours * 3600, "{zone}");
        }
    }

    #[test]
    fn days_follow_the_local_calendar() {
        for (zone, instant, start, end) in [
            // Clocks skip 01:00, so the day is 23 hours long.
            (
                "Europe/London",
                "2027-03-28T12:00:00Z",
                "2027-03-28T00:00:00Z",
                "2027-03-28T23:00:00Z",
            ),
            // Clocks repeat 01:00, so the day is 25 hours long.
            (
                "Europe/London",
                "2027-10-31T12:00:00Z",
                "2027-10-30T23:00:00Z",
                "2027-11-01T00:00:00Z",
            ),
            // Midnight itself is skipped, so the day starts at 01:00.
            (
                "America/Sao_Paulo",
                "2015-10-18T12:00:00Z",
                "2015-10-18T03:00:00Z",
                "2015-10-19T02:00:00Z",
            ),
            // Samoa skipped 30 December 2011 altogether.
            (
                "Pacific/Apia",
                "2011-12-29T20:00:00Z",
                "2011-12-29T10:00:00Z",
                "2011-12-30T10:00:00Z",
            ),
        ] {
            let day = parse_zone(zone)
                .unwrap()
                .day_containing(instant.parse().unwrap());
            assert_eq!(
                day,
                (start.parse().unwrap(), end.parse().unwrap()),
                "{zone} {instant}"
            );
        }
    }

    #[test]
    fn abbreviations_and_clock_changes_follow_the_season() {
        let winter: Timestamp = "2027-01-15T12:00:00Z".parse().unwrap();
        let summer: Timestamp = "2027-07-15T12:00:00Z".parse().unwrap();
        let zone = |name| parse_zone(name).unwrap();
        let london = zone("Europe/London");
        assert_eq!(london.abbreviation(winter).as_deref(), Some("GMT"));
        assert_eq!(london.abbreviation(summer).as_deref(), Some("BST"));
        assert_eq!(zone("Asia/Dubai").abbreviation(winter), None); // only `+04`
        assert_eq!(zone("UTC").abbreviation(winter).as_deref(), Some("UTC"));
        assert_eq!(zone("UTC+5:30").abbreviation(winter), None);

        let spring = "2027-03-28T01:00:00Z".parse().unwrap();
        assert_eq!(london.next_change(winter), Some((spring, 3600)));
        assert_eq!(zone("Asia/Tokyo").next_change(winter), None);
        assert_eq!(zone("UTC").next_change(winter), None);
    }
}
