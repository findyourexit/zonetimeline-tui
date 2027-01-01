//! Domain model for multi-timezone overlap analysis.
//!
//! The central abstraction is a **minute-level bitmap**: for every minute in
//! the visible timeline window we classify whether that instant falls inside
//! every participant's work window (`Ideal`), within shoulder hours for all
//! (`Feasible`), partially reachable (`Partial`), or outside all windows
//! (`None`).  Contiguous runs of the same class are then extracted as
//! [`ClassifiedWindow`]s and ranked so the UI can highlight the best meeting
//! times.

use std::cmp::Reverse;
use std::collections::HashSet;

use anyhow::{Result, ensure};
use clap::ValueEnum;
use jiff::civil::Time;
use jiff::tz::Offset;
use jiff::{SignedDuration, Timestamp};

use serde::{Deserialize, Serialize};

use super::alerts::Alert;
use super::exchanges;
use super::place::{COLORS, Place};
use super::timezones::{ZoneHandle, parse_zone};
use super::weather::WeatherSetting;
use super::windows::{Availability, Schedule, Weekdays, WorkHours, default_presets};

/// Default minutes moved by one press of left or right.
pub const DEFAULT_STEP_MINUTES: u16 = 15;

/// Instants that can be looked at: years 1 to 9000. Stops well short of what
/// [`Timestamp`] can hold, so the longest visible range never overflows it.
const SUPPORTED_SECONDS: std::ops::Range<i64> = -62_135_596_800..221_845_392_000;

/// Controls the display order of timezone rows in the TUI.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum SortMode {
    /// Ascending UTC offset (east-to-west), default.
    #[default]
    UtcOffsetAsc,
    /// Descending UTC offset (west-to-east).
    UtcOffsetDesc,
    /// Alphabetical by label, A-Z.
    LabelAsc,
    /// Alphabetical by label, Z-A.
    LabelDesc,
    /// User-defined drag-and-drop order.
    Manual,
}

impl SortMode {
    /// Cycle to the next sort mode in a fixed ring order.
    pub fn next(self) -> Self {
        match self {
            Self::UtcOffsetAsc => Self::UtcOffsetDesc,
            Self::UtcOffsetDesc => Self::LabelAsc,
            Self::LabelAsc => Self::LabelDesc,
            Self::LabelDesc => Self::Manual,
            Self::Manual => Self::UtcOffsetAsc,
        }
    }

    /// Short human-readable label for the current mode (shown in the status bar).
    pub fn label(self) -> &'static str {
        match self {
            Self::UtcOffsetAsc => "UTC+",
            Self::UtcOffsetDesc => "UTC-",
            Self::LabelAsc => "A-Z",
            Self::LabelDesc => "Z-A",
            Self::Manual => "Manual",
        }
    }
}

/// What the main screen shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ViewMode {
    /// The map above the table (default). Before 0.7 the main view was `timeline`.
    #[default]
    #[serde(alias = "timeline")]
    Both,
    /// The world map alone.
    Map,
    /// The table alone.
    Table,
}

/// What the colour of a place's bar stands for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum BarColor {
    /// The place; brightness shows its working hours (default).
    #[default]
    City,
    /// Working hours: green, amber and grey.
    Status,
}

impl ViewMode {
    /// The next view in the cycle.
    pub fn next(self) -> Self {
        match self {
            Self::Both => Self::Map,
            Self::Map => Self::Table,
            Self::Table => Self::Both,
        }
    }
}

/// The colour of land where clocks match no place on the list.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum LandColor {
    /// Grey, so that a colour always means the same time as that place (default).
    #[default]
    Neutral,
    /// That of the place closest in time, dimmed.
    Closest,
}

/// How times of day are written.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum ClockFormat {
    /// `15:30` (default).
    #[default]
    #[serde(rename = "24h")]
    H24,
    /// `3:30pm`.
    #[serde(rename = "12h")]
    H12,
}

impl ClockFormat {
    /// The other format.
    pub fn toggled(self) -> Self {
        match self {
            Self::H24 => Self::H12,
            Self::H12 => Self::H24,
        }
    }

    /// Write a time of day to the minute.
    pub fn time(self, time: Time) -> String {
        let format = match self {
            Self::H24 => "%H:%M",
            Self::H12 => "%-I:%M%P",
        };
        time.strftime(format).to_string()
    }

    /// Columns taken by the longest result of [`time`](Self::time).
    pub fn time_width(self) -> u16 {
        match self {
            Self::H24 => 5,
            Self::H12 => 7,
        }
    }

    /// Write a whole hour, for an axis: `15` or `3p`.
    pub fn hour(self, hour: i8) -> String {
        match self {
            Self::H24 => format!("{hour:02}"),
            Self::H12 => {
                let half = if hour < 12 { 'a' } else { 'p' };
                format!("{}{half}", (hour + 11) % 12 + 1)
            }
        }
    }

    /// Columns taken by the longest result of [`hour`](Self::hour).
    pub fn hour_width(self) -> u16 {
        match self {
            Self::H24 => 2,
            Self::H12 => 3,
        }
    }
}

/// What a label on the map says below the name.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum MapLabels {
    /// The local time (default).
    #[default]
    Time,
    /// The time zone and its offset from UTC.
    Zone,
}

/// A set of colours for the TUI.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default, ValueEnum)]
#[serde(rename_all = "lowercase")]
#[value(rename_all = "lowercase")]
pub enum ThemeName {
    #[default]
    Midnight,
    Light,
    Colorblind,
    Nord,
    Gruvbox,
    Dracula,
    Catppuccin,
}

impl ThemeName {
    /// Every theme, in the order they are switched through.
    pub const ALL: [Self; 7] = [
        Self::Midnight,
        Self::Light,
        Self::Colorblind,
        Self::Nord,
        Self::Gruvbox,
        Self::Dracula,
        Self::Catppuccin,
    ];

    /// The theme after this one.
    pub fn next(self) -> Self {
        Self::ALL[(self as usize + 1) % Self::ALL.len()]
    }

    /// The name shown to the user.
    pub fn label(self) -> &'static str {
        match self {
            Self::Midnight => "Midnight",
            Self::Light => "Light",
            Self::Colorblind => "Colour-blind-safe",
            Self::Nord => "Nord",
            Self::Gruvbox => "Gruvbox",
            Self::Dracula => "Dracula",
            Self::Catppuccin => "Catppuccin",
        }
    }
}

/// What the map does behind the ambient clock.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum AmbientMap {
    /// Turn to each place in turn, then drift slowly west.
    #[default]
    Drift,
    /// Stay where it is.
    Still,
    /// Keep the places where it is a certain time of day in the middle.
    Follow,
}

impl AmbientMap {
    /// The one after this.
    pub fn next(self) -> Self {
        match self {
            Self::Drift => Self::Still,
            Self::Still => Self::Follow,
            Self::Follow => Self::Drift,
        }
    }
}

/// Most shoulder time on each side of a shift. Any more would change nothing.
pub const MAX_SHOULDER_HOURS: u16 = 24;

/// Night shading at full strength, in percent.
pub const FULL_NIGHT_SHADE: u8 = 100;

/// Everything that defines a session: the places being compared and how to show
/// them. Built from the config file and command line, then edited by the TUI.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionConfig {
    /// Places in the user's own (manual) order.
    pub places: Vec<Place>,
    /// The place times are compared against; `None` means this computer's zone.
    pub home: Option<Place>,
    /// Hours shown, centred on the current instant. `None` shows the home day.
    pub nhours: Option<u16>,
    /// UTC time of day to start at instead of the live clock.
    pub anchor_time: Option<Time>,
    /// Optional plain-text output width override.
    pub width: Option<u16>,
    /// Print plain text instead of starting the TUI.
    pub plain: bool,
    /// Working hours for places without their own.
    pub default_window: WorkHours,
    /// Working hours that can be switched to in place of `default_window`.
    pub hours_presets: Vec<WorkHours>,
    /// Working days for places without their own.
    pub default_days: Weekdays,
    /// Hours added before and after each shift as "shoulder" time.
    pub shoulder_hours: u16,
    /// Minutes moved by one press of left or right.
    pub step_minutes: u16,
    /// Current row sort order.
    pub sort_mode: SortMode,
    /// Which view the TUI opens in.
    pub default_view: ViewMode,
    /// What bar colours stand for.
    pub bar_color: BarColor,
    /// How to colour land that matches no place.
    pub land_color: LandColor,
    /// How times of day are written.
    pub clock: ClockFormat,
    /// What map labels say below the name.
    pub map_labels: MapLabels,
    /// How strongly night darkens the map, from 0 to [`FULL_NIGHT_SHADE`].
    pub night_shade: u8,
    /// Show the overlap row below the places.
    pub overlap_row: bool,
    /// Respond to the mouse.
    pub mouse: bool,
    /// Colours of the TUI.
    pub theme: ThemeName,
    /// What the map does behind the ambient clock.
    pub ambient_map: AmbientMap,
    /// The time of day that map keeps in the middle, if it is to follow one.
    pub ambient_follow: Time,
    /// Whether to show the weather, and in which units.
    pub weather: WeatherSetting,
    /// Alerts to keep, without timers.
    pub alerts: Vec<Alert>,
    /// Ring the terminal's bell for an alert.
    pub alert_bell: bool,
    /// Show a desktop notification for an alert.
    pub alert_desktop: bool,
}

impl Default for SessionConfig {
    fn default() -> Self {
        Self {
            places: Vec::new(),
            home: None,
            nhours: None,
            anchor_time: None,
            width: None,
            plain: false,
            default_window: WorkHours::default(),
            hours_presets: default_presets(),
            default_days: Weekdays::default(),
            shoulder_hours: 1,
            step_minutes: DEFAULT_STEP_MINUTES,
            sort_mode: SortMode::default(),
            default_view: ViewMode::default(),
            bar_color: BarColor::default(),
            land_color: LandColor::default(),
            clock: ClockFormat::default(),
            map_labels: MapLabels::default(),
            night_shade: FULL_NIGHT_SHADE,
            overlap_row: true,
            mouse: true,
            theme: ThemeName::default(),
            ambient_map: AmbientMap::default(),
            ambient_follow: Time::constant(12, 0, 0, 0),
            weather: WeatherSetting::default(),
            alerts: Vec::new(),
            alert_bell: true,
            alert_desktop: true,
        }
    }
}

impl SessionConfig {
    /// The same session with stock exchanges in place of its places. They are open or
    /// closed, with no shoulder time around that.
    pub fn with_exchanges(&self) -> Self {
        Self {
            places: exchanges::places(),
            shoulder_hours: 0,
            ..self.clone()
        }
    }

    /// The instant fixed by `--time` or `anchor_time`, on today's UTC date.
    pub fn pinned_start(&self, now_utc: Timestamp) -> Option<Timestamp> {
        let today = Offset::UTC.to_datetime(now_utc).date();
        Offset::UTC
            .to_timestamp(today.to_datetime(self.anchor_time?))
            .ok()
    }
}

/// A place with its zone resolved and defaults applied.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedZone {
    pub place: Place,
    /// Name shown to the user.
    pub label: String,
    /// Parsed timezone handle for time conversions.
    pub handle: ZoneHandle,
    /// Working hours and days that apply here.
    pub schedule: Schedule,
}

impl ResolvedZone {
    /// The colour that stands for this place, from 1.
    pub fn color(&self) -> u8 {
        self.place.color.unwrap_or(1)
    }

    /// How reachable this place is at `instant`.
    pub fn availability(&self, instant: Timestamp, shoulder_minutes: u16) -> Availability {
        self.schedule
            .availability(self.handle.local_time(instant), shoulder_minutes)
    }
}

/// Classification of a single minute in the bitmap.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MinuteClass {
    /// All zones are within their core work window.
    Ideal,
    /// All zones are reachable (core + shoulder), but not all are in core.
    Feasible,
    /// Only `n` zones are reachable (core + shoulder).
    Partial(u8),
    /// No zone is reachable at this minute.
    None,
}

/// Quality tier for a classified meeting window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowTier {
    /// All participants in core work hours.
    Ideal,
    /// All participants reachable (core or shoulder).
    Feasible,
    /// Best partial overlap found when no Ideal/Feasible window exists.
    LeastBad,
}

/// A contiguous time range sharing the same [`WindowTier`], scored and ranked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClassifiedWindow {
    /// Quality tier of this window.
    pub tier: WindowTier,
    /// UTC start (inclusive).
    pub start_utc: Timestamp,
    /// UTC end (exclusive).
    pub end_utc: Timestamp,
    /// Duration in minutes.
    pub duration_minutes: i64,
    /// How many zones are reachable during this window.
    pub zones_in_window: usize,
    /// Total zones in the session (for context).
    pub total_zones: usize,
}

impl ClassifiedWindow {
    /// How well the window suits everyone, in a word.
    pub fn tier_name(&self) -> &'static str {
        match self.tier {
            WindowTier::Ideal => "ideal",
            WindowTier::Feasible => "feasible",
            WindowTier::LeastBad => "fallback",
        }
    }

    /// How many places it suits: `all 6` or `4/6`.
    pub fn reach(&self) -> String {
        if self.zones_in_window >= self.total_zones {
            format!("all {}", self.total_zones)
        } else {
            format!("{}/{}", self.zones_in_window, self.total_zones)
        }
    }
}

/// How far [`ComparisonModel::nearest_best`] looks, in minutes.
const BEST_SEARCH_MINUTES: usize = 14 * 24 * 60;

/// Top-level model that owns the full result of a comparison.
///
/// Resolves the places, picks the visible range, classifies every minute in it
/// and extracts ranked meeting windows in one pass.
#[derive(Debug, Clone)]
pub struct ComparisonModel {
    session: SessionConfig,
    /// The instant being looked at.
    pub instant: Timestamp,
    /// Zone of the home place.
    pub home: ZoneHandle,
    /// Name of the home place.
    pub home_label: String,
    /// Resolved places in manual order.
    pub zones: Vec<ResolvedZone>,
    /// Start of the visible range.
    pub start_utc: Timestamp,
    /// Length of the visible range. A home day is 23 or 25 hours when clocks change.
    pub total_minutes: i64,
    classified_windows: Vec<ClassifiedWindow>,
}

impl ComparisonModel {
    /// Build the model for `session` as seen at `instant`. Duplicate places are dropped.
    pub fn build(mut session: SessionConfig, instant: Timestamp) -> Result<Self> {
        ensure!(
            SUPPORTED_SECONDS.contains(&instant.as_second()),
            "That date is too far away"
        );
        let zones = resolve_places(&mut session)?;
        let home_place = session.home.clone().unwrap_or_else(|| Place::new("local"));
        let home = parse_zone(&home_place.zone)?;
        let (start_utc, end_utc) = match session.nhours {
            None => home.day_containing(instant),
            Some(hours) => {
                let start = top_of_hour(instant) - SignedDuration::from_hours(i64::from(hours) / 2);
                (start, start + SignedDuration::from_hours(i64::from(hours)))
            }
        };
        let total_minutes = end_utc.duration_since(start_utc).as_mins();
        let bitmap = build_minute_bitmap(
            &zones,
            start_utc,
            total_minutes,
            session.shoulder_hours * 60,
        );
        let classified_windows =
            extract_classified_windows(&bitmap, start_utc, instant, zones.len());

        Ok(Self {
            session,
            instant,
            home,
            home_label: home_place.label(),
            zones,
            start_utc,
            total_minutes,
            classified_windows,
        })
    }

    /// Ranked meeting-window suggestions (Ideal first, then Feasible, then LeastBad).
    pub fn classified_windows(&self) -> &[ClassifiedWindow] {
        &self.classified_windows
    }

    /// Borrow the session config (e.g. for saving or rebuilding).
    pub fn session(&self) -> &SessionConfig {
        &self.session
    }

    /// The next good time to meet after the instant being looked at, or the last one
    /// to start before it. Looks two weeks that way, and settles for a fallback only
    /// if nothing in that time suits everyone.
    pub fn nearest_best(&self, forward: bool) -> Option<ClassifiedWindow> {
        let search = SignedDuration::from_mins(BEST_SEARCH_MINUTES as i64);
        let minute = Timestamp::from_second(self.instant.as_second().div_euclid(60) * 60).ok()?;
        let start = if forward { minute } else { minute - search };
        // A day more than is searched, so that the window found has its true end.
        let classes = build_minute_bitmap(
            &self.zones,
            start,
            search.as_mins() + 24 * 60,
            self.session.shoulder_hours * 60,
        );
        let rank = |class| match class {
            MinuteClass::Ideal => u16::MAX,
            MinuteClass::Feasible => u16::MAX - 1,
            MinuteClass::Partial(places) => u16::from(places),
            MinuteClass::None => 0,
        };
        let mut best: Option<(u16, usize, &[MinuteClass])> = None;
        let mut at = 0;
        for run in classes.chunk_by(|a, b| a == b) {
            let rank = rank(run[0]);
            // What is under way when the search starts has no known beginning.
            let in_range = rank > 0 && (1..BEST_SEARCH_MINUTES).contains(&at);
            let better = best.is_none_or(
                |(other, ..)| {
                    if forward { rank > other } else { rank >= other }
                },
            );
            if in_range && better {
                best = Some((rank, at, run));
            }
            at += run.len();
        }
        let (_, at, run) = best?;
        let (tier, zones_in_window) = match run[0] {
            MinuteClass::Ideal => (WindowTier::Ideal, self.zones.len()),
            MinuteClass::Feasible => (WindowTier::Feasible, self.zones.len()),
            MinuteClass::Partial(places) => (WindowTier::LeastBad, places.into()),
            MinuteClass::None => return None,
        };
        let start_utc = start + SignedDuration::from_mins(at as i64);
        let duration_minutes = run.len() as i64;
        Some(ClassifiedWindow {
            tier,
            start_utc,
            end_utc: start_utc + SignedDuration::from_mins(duration_minutes),
            duration_minutes,
            zones_in_window,
            total_zones: self.zones.len(),
        })
    }
}

/// `instant` with minutes and below cleared.
pub fn top_of_hour(instant: Timestamp) -> Timestamp {
    Timestamp::from_second(instant.as_second().div_euclid(3600) * 3600).unwrap_or(instant)
}

/// Resolve the session's places, dropping duplicates from it in place.
fn resolve_places(session: &mut SessionConfig) -> Result<Vec<ResolvedZone>> {
    let mut seen = HashSet::new();
    let mut zones = Vec::with_capacity(session.places.len());
    for place in &session.places {
        if !seen.insert(place.identity()?) {
            continue;
        }
        zones.push(ResolvedZone {
            label: place.label(),
            handle: parse_zone(&place.zone)?,
            schedule: Schedule {
                hours: place
                    .hours
                    .clone()
                    .unwrap_or_else(|| session.default_window.clone()),
                days: place.days.unwrap_or(session.default_days),
            },
            place: place.clone(),
        });
    }
    choose_colors(&mut zones);
    session.places = zones.iter().map(|zone| zone.place.clone()).collect();
    Ok(zones)
}

/// Give places without a colour the least used one, so the first ten all differ.
fn choose_colors(zones: &mut [ResolvedZone]) {
    let mut uses = [0usize; COLORS as usize];
    for color in zones.iter().filter_map(|zone| zone.place.color) {
        uses[usize::from(color - 1) % uses.len()] += 1;
    }
    for zone in zones.iter_mut().filter(|zone| zone.place.color.is_none()) {
        let least_used = (1..=COLORS)
            .min_by_key(|&color| uses[usize::from(color - 1)])
            .unwrap_or(1);
        uses[usize::from(least_used - 1)] += 1;
        zone.place.color = Some(least_used);
    }
}

/// Count how many of `zones` have `instant` inside their core work window
/// (`in_count`) and how many are reachable via core **or** shoulder
/// (`reach_count`). Single source of truth for the minute bitmap and the TUI
/// ribbon/overlap strip so their availability tiers can never drift apart.
pub fn reach_counts(
    zones: &[ResolvedZone],
    instant: Timestamp,
    shoulder_minutes: u16,
) -> (usize, usize) {
    let mut in_count = 0usize;
    let mut reach_count = 0usize;
    for zone in zones {
        match zone.availability(instant, shoulder_minutes) {
            Availability::Core => {
                in_count += 1;
                reach_count += 1;
            }
            Availability::Shoulder => reach_count += 1,
            Availability::Off => {}
        }
    }
    (in_count, reach_count)
}

/// Classify `(in_count, reach_count)` against `total` zones into a
/// [`MinuteClass`] tier. The canonical rule shared by the minute bitmap and the
/// TUI overlap strip.
pub fn classify_reach(in_count: usize, reach_count: usize, total: usize) -> MinuteClass {
    if total == 0 {
        MinuteClass::None
    } else if in_count == total {
        MinuteClass::Ideal
    } else if reach_count == total {
        MinuteClass::Feasible
    } else if reach_count > 0 {
        MinuteClass::Partial(reach_count as u8)
    } else {
        MinuteClass::None
    }
}

/// Build a minute-resolution bitmap classifying every minute in the timeline.
///
/// For each minute, we count how many zones have that instant inside their
/// core work window (`in_count`) and how many are reachable via core + shoulder
/// (`reach_count`).  The classification follows:
///
/// - `Ideal`:      `in_count == total_zones`
/// - `Feasible`:   `reach_count == total_zones` (but not all in core)
/// - `Partial(n)`: `reach_count == n` where `0 < n < total_zones`
/// - `None`:       `reach_count == 0`
fn build_minute_bitmap(
    zones: &[ResolvedZone],
    start_utc: Timestamp,
    total_minutes: i64,
    shoulder_minutes: u16,
) -> Vec<MinuteClass> {
    (0..total_minutes)
        .map(|minute| {
            let instant = start_utc + SignedDuration::from_mins(minute);
            let (in_count, reach_count) = reach_counts(zones, instant, shoulder_minutes);
            classify_reach(in_count, reach_count, zones.len())
        })
        .collect()
}

/// Extract ranked meeting-window suggestions from the bitmap.
///
/// Strategy:
/// 1. Scan for contiguous `Ideal` runs and contiguous `Feasible` runs.
/// 2. Sort each list by (longest first, closest midpoint to anchor, earliest).
/// 3. If any Ideal or Feasible windows exist, return Ideal then Feasible.
/// 4. Otherwise, find the single best `Partial` run (highest zone count,
///    longest duration) and return it as a `LeastBad` window.
fn extract_classified_windows(
    bitmap: &[MinuteClass],
    start_utc: Timestamp,
    anchor: Timestamp,
    total_zones: usize,
) -> Vec<ClassifiedWindow> {
    let mut ideal_windows = Vec::new();
    let mut feasible_windows = Vec::new();

    // --- Pass 1: Extract contiguous Ideal runs ---
    let mut seg_start: Option<usize> = None;
    for (i, class) in bitmap.iter().enumerate() {
        match (seg_start, class) {
            (None, MinuteClass::Ideal) => seg_start = Some(i),
            (Some(_), MinuteClass::Ideal) => {}
            (Some(s), _) => {
                let seg_start_utc = start_utc + SignedDuration::from_mins(s as i64);
                let seg_end_utc = start_utc + SignedDuration::from_mins(i as i64);
                ideal_windows.push(ClassifiedWindow {
                    tier: WindowTier::Ideal,
                    start_utc: seg_start_utc,
                    end_utc: seg_end_utc,
                    duration_minutes: (i - s) as i64,
                    zones_in_window: total_zones,
                    total_zones,
                });
                seg_start = None;
            }
            _ => {}
        }
    }
    // Handle a run that extends to the end of the bitmap
    if let Some(s) = seg_start {
        let seg_start_utc = start_utc + SignedDuration::from_mins(s as i64);
        let seg_end_utc = start_utc + SignedDuration::from_mins(bitmap.len() as i64);
        ideal_windows.push(ClassifiedWindow {
            tier: WindowTier::Ideal,
            start_utc: seg_start_utc,
            end_utc: seg_end_utc,
            duration_minutes: (bitmap.len() - s) as i64,
            zones_in_window: total_zones,
            total_zones,
        });
    }

    // --- Pass 2: Extract contiguous Feasible runs ---
    seg_start = None;
    for (i, class) in bitmap.iter().enumerate() {
        match (seg_start, class) {
            (None, MinuteClass::Feasible) => seg_start = Some(i),
            (Some(_), MinuteClass::Feasible) => {}
            (Some(s), _) => {
                let seg_start_utc = start_utc + SignedDuration::from_mins(s as i64);
                let seg_end_utc = start_utc + SignedDuration::from_mins(i as i64);
                feasible_windows.push(ClassifiedWindow {
                    tier: WindowTier::Feasible,
                    start_utc: seg_start_utc,
                    end_utc: seg_end_utc,
                    duration_minutes: (i - s) as i64,
                    zones_in_window: total_zones,
                    total_zones,
                });
                seg_start = None;
            }
            _ => {}
        }
    }
    if let Some(s) = seg_start {
        let seg_start_utc = start_utc + SignedDuration::from_mins(s as i64);
        let seg_end_utc = start_utc + SignedDuration::from_mins(bitmap.len() as i64);
        feasible_windows.push(ClassifiedWindow {
            tier: WindowTier::Feasible,
            start_utc: seg_start_utc,
            end_utc: seg_end_utc,
            duration_minutes: (bitmap.len() - s) as i64,
            zones_in_window: total_zones,
            total_zones,
        });
    }

    // --- Ranking: longest duration first, then closest midpoint to anchor, then earliest ---
    let sort_key = |w: &ClassifiedWindow| {
        let midpoint = w.start_utc + SignedDuration::from_mins(w.duration_minutes / 2);
        let distance = midpoint.duration_since(anchor).as_mins().abs();
        (Reverse(w.duration_minutes), distance, w.start_utc)
    };
    ideal_windows.sort_by_key(|w| sort_key(w));
    feasible_windows.sort_by_key(|w| sort_key(w));

    // Return Ideal + Feasible if any exist
    if !ideal_windows.is_empty() || !feasible_windows.is_empty() {
        let mut result = ideal_windows;
        result.extend(feasible_windows);
        return result;
    }

    // --- Fallback: find the single best Partial run as "LeastBad" ---
    // Track the best segment seen so far (highest zone count, then longest)
    let mut best_count: u8 = 0;
    let mut best_seg: Option<(usize, usize, u8)> = None; // (start_idx, end_idx, zone_count)
    let mut partial_start: Option<(usize, u8)> = None;

    // Append a sentinel None to flush any trailing segment
    for (i, class) in bitmap
        .iter()
        .chain(std::iter::once(&MinuteClass::None))
        .enumerate()
    {
        match (partial_start, class) {
            (None, MinuteClass::Partial(n)) => {
                partial_start = Some((i, *n));
            }
            (Some((_s, c)), MinuteClass::Partial(n)) if *n == c => {
                // Continue same-count segment
            }
            (Some((s, c)), _) => {
                // Segment ended — keep if it's the best so far
                if c > best_count
                    || (c == best_count && best_seg.is_none_or(|(bs, be, _)| (i - s) > (be - bs)))
                {
                    best_count = c;
                    best_seg = Some((s, i, c));
                }
                // Start new segment if current minute is also Partial
                if let MinuteClass::Partial(n) = class {
                    partial_start = Some((i, *n));
                } else {
                    partial_start = None;
                }
            }
            _ => {}
        }
    }

    if let Some((s, e, c)) = best_seg {
        let seg_start_utc = start_utc + SignedDuration::from_mins(s as i64);
        let seg_end_utc = start_utc + SignedDuration::from_mins(e as i64);
        return vec![ClassifiedWindow {
            tier: WindowTier::LeastBad,
            start_utc: seg_start_utc,
            end_utc: seg_end_utc,
            duration_minutes: (e - s) as i64,
            zones_in_window: c as usize,
            total_zones,
        }];
    }

    Vec::new()
}

/// Compute a display-order permutation for the zone rows.
///
/// Returns a `Vec<usize>` of indices into `zones` reflecting the requested
/// [`SortMode`].  For `Manual`, the original insertion order is preserved.
pub fn compute_display_order(
    zones: &[ResolvedZone],
    sort_mode: SortMode,
    now_utc: Timestamp,
) -> Vec<usize> {
    let mut indices: Vec<usize> = (0..zones.len()).collect();
    match sort_mode {
        SortMode::UtcOffsetAsc => {
            indices.sort_by(|&a, &b| {
                let oa = zones[a].handle.utc_offset_seconds(now_utc);
                let ob = zones[b].handle.utc_offset_seconds(now_utc);
                oa.cmp(&ob).then_with(|| {
                    zones[a]
                        .label
                        .to_lowercase()
                        .cmp(&zones[b].label.to_lowercase())
                })
            });
        }
        SortMode::UtcOffsetDesc => {
            indices.sort_by(|&a, &b| {
                let oa = zones[a].handle.utc_offset_seconds(now_utc);
                let ob = zones[b].handle.utc_offset_seconds(now_utc);
                ob.cmp(&oa).then_with(|| {
                    zones[a]
                        .label
                        .to_lowercase()
                        .cmp(&zones[b].label.to_lowercase())
                })
            });
        }
        SortMode::LabelAsc => {
            indices.sort_by(|&a, &b| {
                zones[a]
                    .label
                    .to_lowercase()
                    .cmp(&zones[b].label.to_lowercase())
            });
        }
        SortMode::LabelDesc => {
            indices.sort_by(|&a, &b| {
                zones[b]
                    .label
                    .to_lowercase()
                    .cmp(&zones[a].label.to_lowercase())
            });
        }
        SortMode::Manual => {}
    }
    indices
}
