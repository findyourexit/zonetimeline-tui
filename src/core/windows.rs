//! Working hours: daily windows, working days, and shoulder time.
//!
//! A [`WorkWindow`] is a daily time range written `HH:MM-HH:MM`, which may wrap
//! past midnight. [`WorkHours`] are one or more of them with breaks in between. A
//! [`Schedule`] pairs those with the [`Weekdays`] they *start* on, so
//! a Friday 22:00-06:00 shift runs into Saturday without making Saturday a
//! working day. Shoulder time extends each shift on both sides.

use std::fmt;
use std::str::FromStr;

use jiff::civil::{DateTime, Weekday};
use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Total minutes in a day (24 × 60 = 1440).
const MINUTES_PER_DAY: i32 = 24 * 60;
/// Longest break. Anything longer is the night between two days, listed backwards.
const MAX_BREAK: i32 = 12 * 60;

/// Errors produced when working hours or days cannot be parsed.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum WindowError {
    #[error("invalid work window: {0} (expected HH:MM-HH:MM)")]
    Invalid(String),
    #[error("working hours overlap or are out of order: {0}")]
    Disordered(String),
    #[error("invalid working days: {0} (expected e.g. Mon-Fri or Sun,Tue)")]
    InvalidDays(String),
}

/// How reachable someone is at a given instant.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Availability {
    /// Inside working hours.
    Core,
    /// Within shoulder time of a shift.
    Shoulder,
    /// Neither.
    Off,
}

impl Availability {
    /// Stable index for per-state arrays: `Core` = 0, `Shoulder` = 1, `Off` = 2.
    pub const fn index(self) -> usize {
        match self {
            Self::Core => 0,
            Self::Shoulder => 1,
            Self::Off => 2,
        }
    }

    /// The word for it: `core`, `shoulder` or `off`.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Core => "core",
            Self::Shoulder => "shoulder",
            Self::Off => "off",
        }
    }
}

/// A daily work window defined by start and end minutes-of-day.
///
/// If `start_minute > end_minute` the window wraps past midnight; if they are
/// equal it covers 24 hours.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct WorkWindow {
    /// Start of the work window as minutes since midnight (0-1439).
    pub start_minute: u16,
    /// End of the work window as minutes since midnight (0-1439).
    pub end_minute: u16,
}

/// Working hours to switch between unless configured otherwise: 09:00-17:00,
/// 08:00-18:00, 10:00-19:00 and 07:00-15:00.
pub fn default_presets() -> Vec<WorkHours> {
    [(9, 17), (8, 18), (10, 19), (7, 15)]
        .map(|(start, end)| WorkWindow::from_hours(start, end).into())
        .to_vec()
}

impl Default for WorkWindow {
    /// 09:00-17:00.
    fn default() -> Self {
        Self {
            start_minute: 9 * 60,
            end_minute: 17 * 60,
        }
    }
}

impl WorkWindow {
    const fn from_hours(start: u16, end: u16) -> Self {
        Self {
            start_minute: start * 60,
            end_minute: end * 60,
        }
    }

    /// Length of one shift in minutes (1-1440).
    fn length_minutes(self) -> i32 {
        match (i32::from(self.end_minute) - i32::from(self.start_minute))
            .rem_euclid(MINUTES_PER_DAY)
        {
            0 => MINUTES_PER_DAY,
            length => length,
        }
    }
}

impl FromStr for WorkWindow {
    type Err = WindowError;

    fn from_str(input: &str) -> Result<Self, WindowError> {
        input
            .split_once('-')
            .and_then(|(start, end)| {
                Some(Self {
                    start_minute: parse_time(start)?,
                    end_minute: parse_time(end)?,
                })
            })
            .ok_or_else(|| WindowError::Invalid(input.to_string()))
    }
}

impl TryFrom<String> for WorkWindow {
    type Error = WindowError;

    fn try_from(input: String) -> Result<Self, WindowError> {
        input.parse()
    }
}

impl fmt::Display for WorkWindow {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (start, end) = (self.start_minute, self.end_minute);
        write!(
            f,
            "{:02}:{:02}-{:02}:{:02}",
            start / 60,
            start % 60,
            end / 60,
            end % 60
        )
    }
}

impl From<WorkWindow> for String {
    fn from(window: WorkWindow) -> Self {
        window.to_string()
    }
}

/// A day's working hours: one window, or several with breaks in between, written
/// `09:00-12:00,13:00-17:00`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct WorkHours(Vec<WorkWindow>);

impl Default for WorkHours {
    /// 09:00-17:00.
    fn default() -> Self {
        WorkWindow::default().into()
    }
}

impl From<WorkWindow> for WorkHours {
    fn from(window: WorkWindow) -> Self {
        Self(vec![window])
    }
}

impl WorkHours {
    /// Windows in order, one after the other, all within a day of the first start.
    fn new(windows: Vec<WorkWindow>) -> Option<Self> {
        let hours = Self(windows);
        let (first, _) = hours.spans().next()?;
        let mut free_from = first;
        for (start, end) in hours.spans() {
            if !(free_from..=free_from + MAX_BREAK).contains(&start)
                || end > first + MINUTES_PER_DAY
            {
                return None;
            }
            free_from = end;
        }
        Some(hours)
    }

    /// The windows, in order. There is at least one.
    pub fn windows(&self) -> &[WorkWindow] {
        &self.0
    }

    /// Start and end of each window, in minutes since the midnight before the first
    /// one starts. Those past midnight go beyond a day.
    fn spans(&self) -> impl Iterator<Item = (i32, i32)> + '_ {
        let first = self.0.first().map_or(0, |w| i32::from(w.start_minute));
        self.0.iter().map(move |window| {
            let after = (i32::from(window.start_minute) - first).rem_euclid(MINUTES_PER_DAY);
            (first + after, first + after + window.length_minutes())
        })
    }

    /// From the first start to the last end.
    pub fn outline(&self) -> WorkWindow {
        WorkWindow {
            start_minute: self.0[0].start_minute,
            end_minute: self.0[self.0.len() - 1].end_minute,
        }
    }

    /// The same hours from a new first start to a new last end. Breaks that no longer
    /// fit go.
    pub fn with_outline(&self, outline: WorkWindow) -> Self {
        let mut windows = self.0.clone();
        let last = windows.len() - 1;
        windows[0].start_minute = outline.start_minute;
        windows[last].end_minute = outline.end_minute;
        Self::new(windows).unwrap_or_else(|| outline.into())
    }
}

impl FromStr for WorkHours {
    type Err = WindowError;

    fn from_str(input: &str) -> Result<Self, WindowError> {
        let windows = input.split(',').map(str::parse).collect::<Result<_, _>>()?;
        Self::new(windows).ok_or_else(|| WindowError::Disordered(input.to_string()))
    }
}

impl TryFrom<String> for WorkHours {
    type Error = WindowError;

    fn try_from(input: String) -> Result<Self, WindowError> {
        input.parse()
    }
}

impl fmt::Display for WorkHours {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (index, window) in self.0.iter().enumerate() {
            if index > 0 {
                f.write_str(",")?;
            }
            window.fmt(f)?;
        }
        Ok(())
    }
}

impl From<WorkHours> for String {
    fn from(hours: WorkHours) -> Self {
        hours.to_string()
    }
}

/// Parse a `"HH:MM"` time string into minutes since midnight.
fn parse_time(input: &str) -> Option<u16> {
    let (hours, minutes) = input.trim().split_once(':')?;
    let (hours, minutes) = (hours.parse::<u16>().ok()?, minutes.parse::<u16>().ok()?);
    (hours < 24 && minutes < 60).then_some(hours * 60 + minutes)
}

/// Monday-first week, matching the bit order of [`Weekdays`].
pub const WEEK: [Weekday; 7] = [
    Weekday::Monday,
    Weekday::Tuesday,
    Weekday::Wednesday,
    Weekday::Thursday,
    Weekday::Friday,
    Weekday::Saturday,
    Weekday::Sunday,
];

/// Short English name of `day`, e.g. `Mon`.
pub const fn day_name(day: Weekday) -> &'static str {
    match day {
        Weekday::Monday => "Mon",
        Weekday::Tuesday => "Tue",
        Weekday::Wednesday => "Wed",
        Weekday::Thursday => "Thu",
        Weekday::Friday => "Fri",
        Weekday::Saturday => "Sat",
        Weekday::Sunday => "Sun",
    }
}

/// Parse a short or full English weekday name in any case.
fn parse_day(name: &str) -> Option<Weekday> {
    WEEK.into_iter().find(|day| {
        name.eq_ignore_ascii_case(day_name(*day)) || name.eq_ignore_ascii_case(&format!("{day:?}"))
    })
}

/// A set of weekdays, written as `Mon-Fri`, `Sun-Thu`, `Mon,Wed`, `daily` or `none`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Weekdays(u8);

impl Default for Weekdays {
    /// Monday to Friday.
    fn default() -> Self {
        Self(0b001_1111)
    }
}

impl Weekdays {
    /// Every day of the week.
    pub const DAILY: Self = Self(0b111_1111);

    const fn bit(day: Weekday) -> u8 {
        1 << day.to_monday_zero_offset()
    }

    /// Whether `day` is in the set.
    pub const fn contains(self, day: Weekday) -> bool {
        self.0 & Self::bit(day) != 0
    }

    /// Add `day` if absent, remove it if present.
    pub const fn toggle(&mut self, day: Weekday) {
        self.0 ^= Self::bit(day);
    }
}

impl FromStr for Weekdays {
    type Err = WindowError;

    fn from_str(input: &str) -> Result<Self, WindowError> {
        let error = || WindowError::InvalidDays(input.to_string());
        let day = |name: &str| parse_day(name.trim()).ok_or_else(error);
        match input.trim().to_ascii_lowercase().as_str() {
            "daily" => return Ok(Self::DAILY),
            "none" => return Ok(Self(0)),
            _ => {}
        }
        let mut days = Self(0);
        for part in input.split(',') {
            let (first, last) = match part.split_once('-') {
                Some((first, last)) => (day(first)?, day(last)?),
                None => (day(part)?, day(part)?),
            };
            let mut current = first;
            days.0 |= Self::bit(current);
            while current != last {
                current = current.next();
                days.0 |= Self::bit(current);
            }
        }
        Ok(days)
    }
}

impl TryFrom<String> for Weekdays {
    type Error = WindowError;

    fn try_from(input: String) -> Result<Self, WindowError> {
        input.parse()
    }
}

impl fmt::Display for Weekdays {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if *self == Self::DAILY {
            return f.write_str("daily");
        }
        if self.0 == 0 {
            return f.write_str("none");
        }
        // One unbroken run of three or more days reads best as a range; the week
        // is a ring, so Sun-Thu counts.
        let mut starts = WEEK
            .iter()
            .filter(|day| self.contains(**day) && !self.contains(day.previous()));
        if let (Some(first), None, true) = (starts.next(), starts.next(), self.0.count_ones() > 2) {
            let mut last = *first;
            while self.contains(last.next()) {
                last = last.next();
            }
            return write!(f, "{}-{}", day_name(*first), day_name(last));
        }
        let names: Vec<&str> = WEEK
            .iter()
            .filter(|day| self.contains(**day))
            .map(|day| day_name(*day))
            .collect();
        f.write_str(&names.join(","))
    }
}

impl From<Weekdays> for String {
    fn from(days: Weekdays) -> Self {
        days.to_string()
    }
}

/// When someone works: daily hours and the days on which they start.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Schedule {
    pub hours: WorkHours,
    pub days: Weekdays,
}

impl Schedule {
    /// Classify a local wall-clock time, with `shoulder_minutes` on each side of a shift.
    pub fn availability(&self, local: DateTime, shoulder_minutes: u16) -> Availability {
        let minute = i32::from(local.hour()) * 60 + i32::from(local.minute());
        let shoulder = i32::from(shoulder_minutes);
        let today = local.weekday();
        let mut near_shift = false;
        // Yesterday's shift may still be running, and tomorrow's shoulder may
        // already have begun.
        for (day, starts_on) in [(-1, today.previous()), (0, today), (1, today.next())] {
            if !self.days.contains(starts_on) {
                continue;
            }
            for (start, end) in self.hours.spans() {
                let (start, end) = (start + day * MINUTES_PER_DAY, end + day * MINUTES_PER_DAY);
                if (start..end).contains(&minute) {
                    return Availability::Core;
                }
                near_shift |= (start - shoulder..end + shoulder).contains(&minute);
            }
        }
        if near_shift {
            Availability::Shoulder
        } else {
            Availability::Off
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Availability::{Core, Off, Shoulder};
    use super::*;

    /// Availability at `time` on a day in the week of Monday 4 January 2027.
    fn at(schedule: &Schedule, day: Weekday, time: &str, shoulder: u16) -> Availability {
        let date = 4 + day.to_monday_zero_offset();
        let local = format!("2027-01-{date:02}T{time}:00").parse().unwrap();
        schedule.availability(local, shoulder)
    }

    fn schedule(window: &str, days: &str) -> Schedule {
        Schedule {
            hours: window.parse().unwrap(),
            days: days.parse().unwrap(),
        }
    }

    #[test]
    fn day_shift_boundaries_are_half_open_with_no_gap_before_shoulder() {
        let s = schedule("09:00-17:00", "daily");
        for (time, expected) in [
            ("07:59", Off),
            ("08:00", Shoulder),
            ("08:59", Shoulder),
            ("09:00", Core),
            ("16:59", Core),
            ("17:00", Shoulder),
            ("17:59", Shoulder),
            ("18:00", Off),
        ] {
            assert_eq!(at(&s, Weekday::Wednesday, time, 60), expected, "{time}");
        }
        assert_eq!(at(&s, Weekday::Wednesday, "08:59", 0), Off);
        assert_eq!(at(&s, Weekday::Wednesday, "17:00", 0), Off);
    }

    #[test]
    fn overnight_shift_belongs_to_the_day_it_starts() {
        let s = schedule("22:00-06:00", "Mon-Fri");
        for (day, time, expected) in [
            (Weekday::Friday, "23:00", Core),
            (Weekday::Saturday, "05:59", Core), // Friday's shift
            (Weekday::Saturday, "06:30", Shoulder),
            (Weekday::Saturday, "23:00", Off),
            (Weekday::Sunday, "23:00", Off),
            (Weekday::Monday, "03:00", Off), // Sunday has no shift
            (Weekday::Monday, "21:30", Shoulder),
            (Weekday::Tuesday, "03:00", Core), // Monday's shift
            (Weekday::Tuesday, "12:00", Off),
        ] {
            assert_eq!(at(&s, day, time, 60), expected, "{day:?} {time}");
        }
    }

    #[test]
    fn weekends_are_off_by_default() {
        let s = Schedule {
            hours: WorkHours::default(),
            days: Weekdays::default(),
        };
        assert_eq!(at(&s, Weekday::Friday, "10:00", 60), Core);
        assert_eq!(at(&s, Weekday::Saturday, "10:00", 60), Off);
        assert_eq!(at(&s, Weekday::Sunday, "10:00", 60), Off);
    }

    #[test]
    fn shoulder_reaches_across_midnight_only_next_to_a_working_day() {
        let s = schedule("00:30-08:00", "Mon-Fri");
        assert_eq!(at(&s, Weekday::Monday, "23:45", 60), Shoulder); // before Tuesday
        assert_eq!(at(&s, Weekday::Friday, "23:45", 60), Off); // before Saturday
        assert_eq!(at(&s, Weekday::Sunday, "23:45", 60), Shoulder); // before Monday
    }

    #[test]
    fn equal_start_and_end_means_all_day() {
        let s = schedule("09:00-09:00", "Mon");
        assert_eq!(at(&s, Weekday::Monday, "08:00", 0), Off);
        assert_eq!(at(&s, Weekday::Monday, "09:00", 0), Core);
        assert_eq!(at(&s, Weekday::Tuesday, "08:59", 0), Core);
        assert_eq!(at(&s, Weekday::Tuesday, "09:00", 0), Off);
    }

    #[test]
    fn breaks_are_off_or_shoulder_time() {
        let s = schedule("09:00-11:30,13:00-15:00", "Mon-Fri");
        for (time, shoulder, expected) in [
            ("11:29", 0, Core),
            ("11:30", 0, Off),
            ("12:59", 0, Off),
            ("13:00", 0, Core),
            ("15:00", 0, Off),
            ("11:45", 30, Shoulder),
            ("12:15", 30, Off),
            ("12:45", 30, Shoulder),
        ] {
            assert_eq!(at(&s, Weekday::Monday, time, shoulder), expected, "{time}");
        }
        // A break in a night shift, which still belongs to Friday.
        let s = schedule("22:00-01:00,02:00-06:00", "Mon-Fri");
        assert_eq!(at(&s, Weekday::Saturday, "01:30", 0), Off);
        assert_eq!(at(&s, Weekday::Saturday, "02:00", 0), Core);
        assert_eq!(at(&s, Weekday::Monday, "02:00", 0), Off);
    }

    #[test]
    fn hours_with_breaks_round_trip_and_must_be_in_order() {
        let hours: WorkHours = "09:00-12:00, 13:00-17:00".parse().unwrap();
        assert_eq!(hours.to_string(), "09:00-12:00,13:00-17:00");
        for bad in [
            "",
            "09:00-12:00,",
            "13:00-17:00,09:00-12:00",
            "09:00-12:00,11:00-17:00",
            "09:00-12:00,13:00-10:00",
        ] {
            assert!(bad.parse::<WorkHours>().is_err(), "{bad:?}");
        }
        let moved = |outline: &str| hours.with_outline(outline.parse().unwrap()).to_string();
        assert_eq!(moved("08:00-18:00"), "08:00-12:00,13:00-18:00");
        assert_eq!(
            moved("09:00-12:30"),
            "09:00-12:30",
            "the break no longer fits"
        );
        assert_eq!(moved("14:00-22:00"), "14:00-22:00");
    }

    #[test]
    fn weekdays_round_trip_through_text() {
        for (input, shown) in [
            ("mon-fri", "Mon-Fri"),
            ("Sunday-Thursday", "Sun-Thu"),
            ("fri, mon", "Mon,Fri"),
            ("Sat,Sun", "Sat,Sun"),
            ("Mon-Sun", "daily"),
            ("none", "none"),
        ] {
            let days: Weekdays = input.parse().unwrap();
            assert_eq!(days.to_string(), shown, "{input}");
            assert_eq!(shown.parse::<Weekdays>().unwrap(), days, "{input}");
        }
        for bad in ["", "weekday", "mon-", "Łódź"] {
            assert!(bad.parse::<Weekdays>().is_err(), "{bad:?}");
        }
    }

    #[test]
    fn work_window_round_trips_and_rejects_bad_times() {
        let window: WorkWindow = " 08:30 - 17:05".parse().unwrap();
        assert_eq!(window.to_string(), "08:30-17:05");
        for bad in ["", "09:00", "24:00-17:00", "09:60-17:00", "nine-five"] {
            assert!(bad.parse::<WorkWindow>().is_err(), "{bad:?}");
        }
    }
}
