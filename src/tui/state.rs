//! TUI application state machine.
//!
//! [`AppState`] is the single source of truth for the interactive session.
//! Every user action maps to a method on it; the view layer only reads it.
//!
//! One instant drives everything on screen: the live clock, or the time the user
//! has moved to ([`pinned`](AppState::pinned)).

use anyhow::{Result, anyhow, bail};
use jiff::civil::{Time, Weekday};
use jiff::{SignedDuration, Timestamp};
use ratatui::layout::Rect;

use crate::config::{FileConfig, Store};
use crate::core::alerts::{Request, Target, format_length, parse_request};
use crate::core::cities::Candidate;
use crate::core::goto::{parse_goto, parse_time_of_day};
use crate::core::model::{
    AmbientMap, ComparisonModel, FULL_NIGHT_SHADE, MapLabels, ResolvedZone, SessionConfig,
    SortMode, ViewMode, compute_display_order,
};
use crate::core::place::{Place, split_name};
use crate::core::timezones::{ZoneHandle, parse_zone};
use crate::core::weather::{Spot, WeatherSetting};
use crate::core::windows::{Schedule, Weekdays, WorkHours, WorkWindow};
use crate::online::{self, Reply};
use crate::tui::ambient::{Ambient, entries};
use crate::tui::forms::{Modal, OnlineSearch, Pane, TIME_SLOTS, matches, time_slot_index_for_time};
use crate::tui::map::locations::{locate_place, wrap_lon};
use crate::tui::map::viewport::{Viewport, ZOOMS};
use crate::tui::weather::{Report, Reports, spot};

/// Shown when a move is attempted while the list is sorted automatically.
const MOVE_NEEDS_MANUAL_SORT: &str = "Places only move in Manual sort (press o to change)";
/// Shown when an edit is not saved because the list came from the command line.
const SESSION_ONLY: &str = "Not saved: these places are for this session (press s to keep them)";
/// Shown when stock exchanges take the place of the user's own list.
const EXCHANGES_SHOWN: &str = "Stock exchanges (press M for your places)";
/// Minutes an alert may be late, as after the computer was asleep. Timers always ring.
const ALERT_GRACE_MINUTES: i64 = 5;
/// How much one press changes the night shading, in percent.
const NIGHT_SHADE_STEP: u8 = 25;
/// Hours shown at each step of zooming in on the timeline.
const TIMELINE_ZOOMS: [u16; 4] = [12, 6, 3, 1];

/// A one-off timer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Timer {
    pub ends: Timestamp,
    /// How long it was set for.
    pub minutes: i64,
}

/// The user's own list while stock exchanges are on screen.
#[derive(Debug, Clone)]
struct OwnPlaces {
    places: Vec<Place>,
    shoulder_hours: u16,
    selected: usize,
}

/// Central application state for the TUI session.
#[derive(Debug, Clone)]
pub struct AppState {
    pub session: SessionConfig,
    pub model: ComparisonModel,
    pub now_utc: Timestamp,
    /// The time being looked at, or `None` to follow the live clock.
    pub pinned: Option<Timestamp>,
    /// Selected row, as an index into `display_order`.
    pub selected_zone: usize,
    /// Fade every place but the selected one.
    pub focus: bool,
    pub show_help: bool,
    /// Page of help on screen, counted on past the last one; drawing wraps it.
    pub help_page: usize,
    /// This is the first run of a new version, so help starts with what's new.
    pub updated: bool,
    /// Show the clock changes ahead.
    pub show_clock_changes: bool,
    /// Show the line of keys at the bottom.
    pub show_keys: bool,
    pub status: Option<String>,
    pub modal: Option<Modal>,
    /// Row order on screen, as indices into `model.zones`.
    pub display_order: Vec<usize>,
    /// What the main screen shows.
    pub view: ViewMode,
    /// Hours on the timeline when zoomed in, or `None` for the whole range.
    pub timeline_hours: Option<u16>,
    /// How far the map is zoomed in, as an index into [`ZOOMS`].
    pub map_zoom: usize,
    /// Whether the map is zoomed out past its default to show the whole world.
    pub map_whole: bool,
    /// Where the map has been moved to, as latitude and longitude. `None` keeps the
    /// selected place in the middle.
    pub map_center: Option<(f64, f64)>,
    /// The ambient view, if that is what is on screen.
    pub ambient: Option<Ambient>,
    pub timers: Vec<Timer>,
    /// Alerts that went off and have not been seen yet.
    pub ringing: Vec<String>,
    /// When alerts were last looked at.
    alerts_checked: Timestamp,
    own: Option<OwnPlaces>,
    /// Why nothing may be fetched from the internet, if so.
    pub offline: Option<&'static str>,
    reports: Reports,
    /// A search to send.
    search: Option<String>,
    /// Where edits are saved; `None` keeps them in memory.
    pub store: Option<Store>,
}

impl AppState {
    /// Create the state for `model`, pinned if the session asks for a fixed time.
    pub fn new(model: ComparisonModel, now_utc: Timestamp) -> Self {
        let session = model.session().clone();
        let display_order = compute_display_order(&model.zones, session.sort_mode, model.instant);
        Self {
            pinned: session.pinned_start(now_utc),
            view: session.default_view,
            session,
            model,
            now_utc,
            selected_zone: 0,
            focus: false,
            show_help: false,
            help_page: 0,
            updated: false,
            show_clock_changes: false,
            show_keys: true,
            timeline_hours: None,
            map_zoom: 0,
            map_whole: false,
            map_center: None,
            status: None,
            modal: None,
            display_order,
            ambient: None,
            timers: Vec::new(),
            ringing: Vec::new(),
            alerts_checked: now_utc,
            own: None,
            offline: None,
            reports: Reports::default(),
            search: None,
            store: None,
        }
    }

    /// Update the wall-clock time, rebuilding the model when a live minute passes.
    /// Returns whether a new minute has begun.
    pub fn refresh_now(&mut self, now_utc: Timestamp) -> Result<bool> {
        let same_minute = self.now_utc.as_second() / 60 == now_utc.as_second() / 60;
        if same_minute {
            return Ok(false);
        }
        self.now_utc = now_utc;
        if self.pinned.is_none() {
            self.rebuild()?;
        }
        Ok(true)
    }

    /// The instant everything on screen describes.
    pub fn instant(&self) -> Timestamp {
        self.pinned.unwrap_or(self.now_utc)
    }

    /// Minutes of shoulder time on each side of a shift.
    pub fn shoulder_minutes(&self) -> u16 {
        self.session.shoulder_hours * 60
    }

    /// The place on the selected row.
    pub fn selected_place(&self) -> Option<&ResolvedZone> {
        self.display_order
            .get(self.selected_zone)
            .map(|&index| &self.model.zones[index])
    }

    /// Whether `zone` is the chosen home.
    pub fn is_home(&self, zone: &ResolvedZone) -> bool {
        self.session
            .home
            .as_ref()
            .is_some_and(|home| same_place(home, &zone.place))
    }

    /// Show the map and table, then the map alone, then the table alone.
    pub fn cycle_view(&mut self) {
        self.view = self.view.next();
        self.status = None;
    }

    /// Fade every place but the selected one, or stop doing so.
    pub fn toggle_focus(&mut self) {
        self.focus = !self.focus;
        self.status = None;
    }

    /// Open the help overlay at its first page.
    pub fn open_help(&mut self) {
        self.show_help = true;
        self.help_page = 0;
    }

    /// Switch between the 24-hour and 12-hour clock.
    pub fn toggle_clock(&mut self) {
        let clock = self.session.clock.toggled();
        self.session.clock = clock;
        self.status = None;
        self.keep_setting(|file| file.general.clock = Some(clock));
    }

    /// Switch to the next theme.
    pub fn cycle_theme(&mut self) {
        let theme = self.session.theme.next();
        self.session.theme = theme;
        self.status = Some(format!("Theme: {}", theme.label()));
        self.keep_setting(|file| file.general.theme = Some(theme));
    }

    /// Whether stock exchanges are shown instead of the user's places.
    pub fn shows_exchanges(&self) -> bool {
        self.own.is_some()
    }

    /// Show stock exchanges instead of the user's places, or go back to those.
    pub fn toggle_exchanges(&mut self) {
        self.with_ambient(|ambient, state| {
            ambient.turn(state, &entries(state), Ambient::restart);
        });
        let (session, selected, own) = match &self.own {
            Some(own) => {
                let mut session = self.session.clone();
                session.places.clone_from(&own.places);
                session.shoulder_hours = own.shoulder_hours;
                (session, own.selected, None)
            }
            None => {
                let own = OwnPlaces {
                    places: self.session.places.clone(),
                    shoulder_hours: self.session.shoulder_hours,
                    selected: self.selected_index(),
                };
                (self.session.with_exchanges(), 0, Some(own))
            }
        };
        if let Err(error) = self.apply_session(session, selected) {
            self.status = Some(error.to_string());
            return;
        }
        self.own = own;
        if self.shows_exchanges() {
            self.selected_zone = 0;
        }
        self.focus = false;
        self.map_center = None;
        self.status = None;
    }

    /// Whether the list on screen can be edited. Says so if it cannot.
    pub fn can_edit_places(&mut self) -> bool {
        if self.shows_exchanges() {
            self.status = Some(EXCHANGES_SHOWN.to_string());
        }
        !self.shows_exchanges()
    }

    /// The user's own places, even while exchanges are on screen.
    fn own_places(&self) -> &[Place] {
        self.own
            .as_ref()
            .map_or(&self.session.places, |own| &own.places)
    }

    /// Open the list of alerts.
    pub fn open_alerts(&mut self) {
        self.status = None;
        self.modal = Some(Modal::Alerts { selected: 0 });
    }

    /// Open the box for a new alert.
    pub fn open_new_alert(&mut self) {
        self.modal = Some(Modal::NewAlert {
            input: String::new(),
            error: None,
        });
    }

    /// Delete the alert or timer selected in the list.
    pub fn delete_alert(&mut self) {
        let Some(Modal::Alerts { selected }) = &mut self.modal else {
            return;
        };
        let alerts = self.session.alerts.len();
        if *selected < alerts {
            self.session.alerts.remove(*selected);
        } else if *selected - alerts < self.timers.len() {
            self.timers.remove(*selected - alerts);
        }
        let left = self.session.alerts.len() + self.timers.len();
        *selected = (*selected).min(left.saturating_sub(1));
        self.save_alerts();
    }

    fn save_alerts(&mut self) {
        let alerts = self.session.alerts.clone();
        self.keep_setting(|file| file.alerts.list = alerts);
    }

    /// Alerts and timers that went off since this was last called. They are also kept
    /// in `ringing` until the user has seen them.
    pub fn due_alerts(&mut self, now: Timestamp) -> Vec<String> {
        let mut due = Vec::new();
        self.timers.retain(|timer| {
            let is_over = timer.ends <= now;
            if is_over {
                due.push(format!("{} timer finished", format_length(timer.minutes)));
            }
            !is_over
        });
        let minute = |instant: Timestamp| instant.as_second().div_euclid(60);
        let last = minute(now);
        let first = (minute(self.alerts_checked) + 1).max(last - ALERT_GRACE_MINUTES);
        self.alerts_checked = now;
        for minute in first..=last {
            let Ok(minute) = Timestamp::from_second(minute * 60) else {
                continue;
            };
            for alert in &self.session.alerts {
                if alert.is_due(minute, &self.schedule_of(&alert.target)) {
                    due.push(alert.describe(self.session.clock));
                }
            }
        }
        for text in &due {
            let time = self.model.home.local_time(now).time();
            let time = self.session.clock.time(time);
            self.ringing.push(format!("{time}  {text}"));
        }
        due
    }

    /// The hours an alert goes by: those of the place on the list, if it is there.
    fn schedule_of(&self, target: &Target) -> Schedule {
        let wanted = target.place();
        let listed = self
            .own_places()
            .iter()
            .find(|place| matches!(target, Target::Place(_)) && same_place(place, &wanted));
        let place = listed.unwrap_or(&wanted);
        Schedule {
            hours: place
                .hours
                .clone()
                .unwrap_or_else(|| self.session.default_window.clone()),
            days: place.days.unwrap_or(self.session.default_days),
        }
    }

    /// Open the ambient view, which is always live.
    pub fn open_ambient(&mut self) {
        self.look_at(None);
        self.focus = false;
        self.show_help = false;
        self.modal = None;
        self.ambient = Some(Ambient::new(self.now_utc, 0.0));
    }

    /// Move the ambient view on to `now`. Returns whether to draw it again.
    pub fn tick_ambient(&mut self, now: Timestamp) -> bool {
        self.with_ambient(|ambient, state| ambient.tick(now, state))
            .unwrap_or(false)
    }

    /// Whether the ambient map is on its way somewhere.
    pub fn ambient_is_turning(&self) -> bool {
        self.ambient
            .as_ref()
            .is_some_and(|ambient| ambient.is_turning(self, &entries(self)))
    }

    /// Hold the next or previous place in the ambient view.
    pub fn step_ambient(&mut self, forward: bool) {
        self.with_ambient(|ambient, state| ambient.step(forward, state));
    }

    /// Change what the ambient map does.
    pub fn cycle_ambient_map(&mut self) {
        self.set_ambient_map(self.session.ambient_map.next(), self.session.ambient_follow);
    }

    fn set_ambient_map(&mut self, map: AmbientMap, follow: Time) {
        self.with_ambient(|ambient, state| {
            let entries = entries(state);
            ambient.turn(state, &entries, |_| {});
        });
        let new_time = follow != self.session.ambient_follow;
        self.session.ambient_map = map;
        self.session.ambient_follow = follow;
        self.keep_setting(|file| {
            file.general.ambient_map = Some(map);
            if new_time {
                file.general.ambient_follow = Some(follow.strftime("%H:%M").to_string());
            }
        });
    }

    /// Open the box for the time that the ambient map follows.
    pub fn open_follow(&mut self) {
        self.modal = Some(Modal::Follow {
            input: String::new(),
            error: None,
        });
    }

    fn with_ambient<T>(&mut self, change: impl FnOnce(&mut Ambient, &Self) -> T) -> Option<T> {
        let mut ambient = self.ambient.take()?;
        let result = change(&mut ambient, self);
        self.ambient = Some(ambient);
        Some(result)
    }

    /// Show the weather in Celsius, then Fahrenheit, then not at all.
    pub fn cycle_weather(&mut self) {
        if let Some(reason) = self.offline {
            self.status = Some(reason.to_string());
            return;
        }
        let weather = self.session.weather.next();
        self.session.weather = weather;
        self.status = Some(match weather {
            WeatherSetting::Off => "Weather: off".to_string(),
            shown => format!("Weather: {}, from Open-Meteo.com", shown.unit()),
        });
        self.keep_setting(|file| file.general.weather = Some(weather));
    }

    /// The setting to show the weather by, if it is to be shown.
    pub fn shown_weather(&self) -> Option<WeatherSetting> {
        let weather = self.session.weather;
        (weather != WeatherSetting::Off && self.offline.is_none()).then_some(weather)
    }

    /// The weather at `spot`, if it is known.
    pub fn weather_at(&self, spot: Spot) -> Option<Report> {
        self.reports.at(spot, self.now_utc)
    }

    /// Why the weather could not be updated.
    pub fn weather_problem(&self) -> Option<&str> {
        self.reports.problem.as_deref()
    }

    /// What to ask for from the internet now. Each request has to be sent, and the
    /// answer given to [`receive`](Self::receive).
    pub fn online_requests(&mut self, now: Timestamp) -> Vec<online::Request> {
        let mut requests: Vec<_> = self
            .search
            .take()
            .map(online::Request::Search)
            .into_iter()
            .collect();
        if self.shown_weather().is_some() {
            let home = self.ambient.as_ref().and_then(|_| entries(self)[0].spot);
            let zones = self.model.zones.iter();
            let spots = zones.filter_map(|zone| spot(&locate_place(zone, now)));
            let wanted = self.reports.wanted(spots.chain(home), now);
            requests.extend(wanted.map(online::Request::Weather));
        }
        requests
    }

    /// Take an answer from the internet.
    pub fn receive(&mut self, reply: Reply, now: Timestamp) {
        match reply {
            Reply::Weather(spots, weather) => self.reports.receive(&spots, weather, now),
            Reply::Search(query, found) => {
                let Some(Modal::AddZone {
                    results,
                    selected,
                    scroll_offset,
                    online,
                    ..
                }) = &mut self.modal
                else {
                    return;
                };
                // Something else may have been typed since.
                if *online != OnlineSearch::Waiting(query) {
                    return;
                }
                *online = match found {
                    Ok(cities) => {
                        *results = cities.into_iter().map(Candidate::Found).collect();
                        (*selected, *scroll_offset) = (0, 0);
                        OnlineSearch::Done
                    }
                    Err(failure) => OnlineSearch::Failed(failure.reason),
                };
            }
        }
    }

    /// Search online for what is typed in the add box.
    pub fn search_online(&mut self) {
        let Some(Modal::AddZone { input, online, .. }) = &mut self.modal else {
            return;
        };
        let query = split_name(input).1.trim();
        *online = if let Some(reason) = self.offline {
            OnlineSearch::Failed(reason.to_string())
        } else if query.chars().count() < 2 {
            OnlineSearch::Failed("type the name of a city first".to_string())
        } else {
            self.search = Some(query.to_string());
            OnlineSearch::Waiting(query.to_string())
        };
    }

    /// Switch map labels between the local time and the time zone.
    pub fn toggle_map_labels(&mut self) {
        let (labels, message) = match self.session.map_labels {
            MapLabels::Time => (MapLabels::Zone, "Map labels: time zone"),
            MapLabels::Zone => (MapLabels::Time, "Map labels: local time"),
        };
        self.session.map_labels = labels;
        self.status = Some(message.to_string());
        self.keep_setting(|file| file.general.map_labels = Some(labels));
    }

    /// Make the night side of the map a step darker, going from full back to none.
    pub fn cycle_night_shade(&mut self) {
        let shade = if self.session.night_shade >= FULL_NIGHT_SHADE {
            0
        } else {
            (self.session.night_shade / NIGHT_SHADE_STEP + 1) * NIGHT_SHADE_STEP
        };
        self.session.night_shade = shade;
        self.status = Some(match shade {
            0 => "Night shading: off".to_string(),
            shade => format!("Night shading: {shade}%"),
        });
        self.keep_setting(|file| file.general.night_shade = Some(shade));
    }

    /// Show or hide the overlap row.
    pub fn toggle_overlap_row(&mut self) {
        let shown = !self.session.overlap_row;
        self.session.overlap_row = shown;
        let word = if shown { "shown" } else { "hidden" };
        self.status = Some(format!("Overlap row: {word}"));
        self.keep_setting(|file| file.general.overlap_row = Some(shown));
    }

    /// Switch to the next of the preset working hours, for every place without its own.
    pub fn cycle_hours_preset(&mut self) {
        let places = &self.session.places;
        let own = places.iter().filter(|place| place.hours.is_some()).count();
        if own == places.len() {
            self.status = Some("Every place has its own hours (press e to edit)".to_string());
            return;
        }
        let mut session = self.session.clone();
        let presets = &session.hours_presets;
        let current = presets
            .iter()
            .position(|hours| *hours == session.default_window);
        let next = current.map_or(0, |index| (index + 1) % presets.len());
        let Some(hours) = presets.get(next).cloned() else {
            return;
        };
        session.default_window = hours.clone();
        if let Err(error) = self.apply_session(session, self.selected_index()) {
            self.status = Some(error.to_string());
            return;
        }
        let clock = |minute: u16| {
            let time = Time::constant((minute / 60) as i8, (minute % 60) as i8, 0, 0);
            self.session.clock.time(time)
        };
        let spans: Vec<String> = hours
            .windows()
            .iter()
            .map(|span| format!("{}–{}", clock(span.start_minute), clock(span.end_minute)))
            .collect();
        let spans = spans.join(", ");
        let kept = match own {
            0 => String::new(),
            1 => " · 1 place keeps its own".to_string(),
            own => format!(" · {own} places keep their own"),
        };
        self.status = Some(format!("Working hours: {spans}{kept}"));
        self.keep_setting(|file| file.overlap.default_window = hours);
    }

    /// Move to the start of the next or previous good time to meet.
    pub fn go_to_best(&mut self, forward: bool) {
        let Some(window) = self.model.nearest_best(forward) else {
            self.status = Some("No other good time within two weeks".to_string());
            return;
        };
        self.go_to(window.start_utc);
        if self.pinned != Some(window.start_utc) {
            return;
        }
        let home = &self.model.home;
        let start = home.local_time(window.start_utc);
        let end = home.local_time(window.end_utc);
        let clock = self.session.clock;
        self.status = Some(format!(
            "{} {}–{} {} · {} · {}",
            start.strftime("%a %d %b"),
            clock.time(start.time()),
            clock.time(end.time()),
            self.model.home_label,
            window.reach(),
            window.tier_name(),
        ));
    }

    /// Start and length in minutes of the time the bars cover.
    pub fn timeline(&self) -> (Timestamp, i64) {
        let whole = (self.model.start_utc, self.model.total_minutes);
        let Some(hours) = self.timeline_hours else {
            return whole;
        };
        let minutes = i64::from(hours) * 60;
        let middle = self.instant().as_second().div_euclid(60);
        Timestamp::from_second((middle - minutes / 2) * 60).map_or(whole, |start| (start, minutes))
    }

    /// Whether the time being looked at stays in the middle of the bars, rather than
    /// moving across a fixed day.
    pub fn timeline_is_centred(&self) -> bool {
        self.timeline_hours.is_some() || self.session.nhours.is_some()
    }

    /// The time under one of the `width` columns of the bars, to a round minute.
    pub fn time_at_column(&self, column: u16, width: u16) -> Timestamp {
        let (start, minutes) = self.timeline();
        let width = i64::from(width.max(1));
        let middle = (i64::from(column) * 2 + 1) * minutes / (width * 2);
        let round = [15, 5].into_iter().find(|round| round * width <= minutes);
        let round = round.unwrap_or(1);
        let first = start.as_second().div_euclid(60);
        let minute = (first + middle + round / 2).div_euclid(round) * round;
        let last = (first + minutes - 1).div_euclid(round) * round;
        Timestamp::from_second(minute.min(last).max(first) * 60).unwrap_or(start)
    }

    /// Show fewer hours on the timeline, or more.
    pub fn zoom_timeline(&mut self, closer: bool) {
        let whole = self.model.total_minutes;
        let now = self.timeline_hours.map_or(whole, |h| i64::from(h) * 60);
        let mut levels = TIMELINE_ZOOMS
            .into_iter()
            .filter(|hours| i64::from(*hours) * 60 < whole);
        self.timeline_hours = if closer {
            levels
                .find(|hours| i64::from(*hours) * 60 < now)
                .or(self.timeline_hours)
        } else {
            levels.rfind(|hours| i64::from(*hours) * 60 > now)
        };
        self.status = Some(match self.timeline_hours {
            None => "Timeline: everything".to_string(),
            Some(1) => "Timeline: 1 hour".to_string(),
            Some(hours) => format!("Timeline: {hours} hours"),
        });
    }

    /// Whether the default (zoom 1) map in `area` crops longitude.
    pub fn default_map_is_cropped(&self, area: Rect) -> bool {
        Viewport::fit(area, ZOOMS[0], (0.0, 0.0)).is_some_and(|view| view.is_cropped())
    }

    /// The part of the world that a map drawn in `area` shows.
    pub fn map_viewport(&self, area: Rect) -> Option<Viewport> {
        if self.map_zoom == 0 && self.map_whole {
            return Viewport::whole(area);
        }
        if self.map_zoom == 0 && self.map_center.is_none() {
            let probe = Viewport::fit(area, ZOOMS[0], (0.0, 0.0))?;
            if !probe.is_cropped() {
                return Some(probe);
            }
            let mid = self.best_cropped_longitude(probe.lon_span);
            return Viewport::fit(area, ZOOMS[0], (0.0, mid));
        }
        let center = self.map_center.or_else(|| {
            let location = locate_place(self.selected_place()?, self.instant());
            Some((location.lat, location.lon))
        });
        Viewport::fit(area, ZOOMS[self.map_zoom], center.unwrap_or_default())
    }

    /// Choose the middle longitude for a cropped default map: keeps the selected
    /// place within a 10% margin, then home if it can be, then as many others as
    /// possible, and stays steady when selection moves among places already in view.
    fn best_cropped_longitude(&self, lon_span: f64) -> f64 {
        let instant = self.instant();
        let lons: Vec<f64> = self
            .display_order
            .iter()
            .map(|&index| locate_place(&self.model.zones[index], instant).lon)
            .collect();
        if lons.is_empty() {
            return 0.0;
        }
        let selected_lon = self
            .selected_place()
            .map(|zone| locate_place(zone, instant).lon);
        let half = lon_span / 2.0;
        let selected_limit = half - lon_span * 0.1;
        let home_lon = self
            .display_order
            .iter()
            .map(|&index| &self.model.zones[index])
            .find(|zone| zone.handle == self.model.home)
            .map(|zone| locate_place(zone, instant).lon);
        let mut best: Option<((bool, usize), f64, f64)> = None;

        for step in 0..72 {
            let cand = -180.0 + f64::from(step) * 5.0;
            if let Some(sel) = selected_lon
                && wrap_lon(sel - cand).abs() > selected_limit + 1e-9
            {
                continue;
            }
            let mut count = 0usize;
            let mut sin_sum = 0.0f64;
            let mut cos_sum = 0.0f64;
            for &lon in &lons {
                if wrap_lon(lon - cand).abs() < half {
                    count += 1;
                    let rad = lon.to_radians();
                    sin_sum += rad.sin();
                    cos_sum += rad.cos();
                }
            }
            let circ_mid = if sin_sum.hypot(cos_sum) > 1e-9 {
                sin_sum.atan2(cos_sum).to_degrees()
            } else {
                0.0
            };
            let gap = wrap_lon(cand - circ_mid).abs();
            let shows_home =
                home_lon.is_some_and(|lon| wrap_lon(lon - cand).abs() <= selected_limit + 1e-9);
            let rank = (shows_home, count);
            let better = best.is_none_or(|(best_rank, best_gap, _)| {
                rank > best_rank || (rank == best_rank && gap < best_gap - 1e-9)
            });
            if better {
                best = Some((rank, gap, cand));
            }
        }
        best.map_or(selected_lon.unwrap_or(0.0), |(_, _, cand)| cand)
    }

    /// Zoom the map drawn in `area` in or out. What is under the cell `at` stays
    /// there; without one, the middle does.
    pub fn zoom_map(&mut self, area: Rect, closer: bool, at: Option<(u16, u16)>) {
        let Some(before) = self.map_viewport(area) else {
            return;
        };
        let default_cropped = self.default_map_is_cropped(area);
        if !closer && self.map_zoom == 0 {
            if default_cropped {
                self.map_whole = true;
            }
            self.map_center = None;
            self.status = Some("Map: whole world".to_string());
            return;
        }
        if closer && self.map_zoom == 0 && self.map_whole {
            self.map_whole = false;
            if default_cropped {
                self.status = Some("Map: fills the window".to_string());
                return;
            }
        }
        let zoom = if closer {
            (self.map_zoom + 1).min(ZOOMS.len() - 1)
        } else {
            self.map_zoom.saturating_sub(1)
        };
        if zoom != self.map_zoom {
            self.map_zoom = zoom;
            let at = at.filter(|&(x, y)| before.contains(x, y));
            if let (Some((x, y)), Some(after)) = (at, self.map_viewport(area)) {
                self.map_center = Some(after.center_with(before.point_at(x, y), x, y));
            }
            self.settle_map(area);
        }
        self.status = Some(match ZOOMS[zoom] {
            1 if default_cropped => "Map: fills the window".to_string(),
            1 => "Map: whole world".to_string(),
            times => format!("Map: {times}×"),
        });
    }

    /// Move the map drawn in `area` by a number of cells.
    pub fn pan_map(&mut self, area: Rect, columns: f64, rows: f64) {
        if self.map_zoom == 0 {
            self.status = Some("Zoom in with + to move the map".to_string());
        } else if let Some(viewport) = self.map_viewport(area) {
            self.map_center = Some(viewport.center_after(columns, rows));
            self.settle_map(area);
            self.status = None;
        }
    }

    /// Forget any distance the map was asked to move beyond its edge.
    fn settle_map(&mut self, area: Rect) {
        if self.map_zoom == 0 {
            self.map_center = None;
        } else if self.map_center.is_some() {
            self.map_center = self.map_viewport(area).map(|view| view.center());
        }
    }

    /// Show the whole map and the whole timeline.
    pub fn reset_zoom(&mut self) {
        self.timeline_hours = None;
        self.map_zoom = 0;
        self.map_whole = false;
        self.map_center = None;
        self.status = None;
    }

    /// Look at a given time.
    pub fn go_to(&mut self, instant: Timestamp) {
        self.look_at(Some(instant));
    }

    /// Look at `pinned`, or return to the live clock.
    fn look_at(&mut self, pinned: Option<Timestamp>) {
        let previous = std::mem::replace(&mut self.pinned, pinned);
        self.status = None;
        if let Err(error) = self.rebuild() {
            self.pinned = previous;
            self.status = Some(error.to_string());
        }
    }

    /// Move to the previous (`-1`) or next (`1`) whole step.
    pub fn step(&mut self, direction: i64) {
        let step = i64::from(self.session.step_minutes);
        let minute = self.instant().as_second().div_euclid(60);
        let target = if direction < 0 {
            (minute - 1).div_euclid(step) * step
        } else {
            (minute.div_euclid(step) + 1) * step
        };
        if let Ok(instant) = Timestamp::from_second(target * 60) {
            self.look_at(Some(instant));
        }
    }

    /// Move by whole hours.
    pub fn shift_hours(&mut self, hours: i64) {
        if let Ok(instant) = self
            .instant()
            .checked_add(SignedDuration::from_hours(hours))
        {
            self.look_at(Some(instant));
        }
    }

    /// Move to the same time of day at home on the next or previous day.
    pub fn shift_day(&mut self, forward: bool) {
        let instant = self.instant();
        let local = self.model.home.local_time(instant);
        let (target, fallback) = if forward {
            (local.tomorrow(), 24)
        } else {
            (local.yesterday(), -24)
        };
        // The clocks may skip that time of day; a plain 24 hours is close enough.
        let target = target
            .ok()
            .and_then(|local| self.model.home.instant_at(local))
            .or_else(|| {
                instant
                    .checked_add(SignedDuration::from_hours(fallback))
                    .ok()
            });
        if let Some(target) = target {
            self.look_at(Some(target));
        }
    }

    /// Return to the live clock and follow it.
    pub fn jump_to_now(&mut self) {
        self.look_at(None);
    }

    /// Select the place on `row`, bringing it to the middle of a zoomed map.
    pub fn select(&mut self, row: usize) {
        self.selected_zone = row.min(self.display_order.len().saturating_sub(1));
        self.map_center = None;
        self.status = None;
    }

    /// Select a place picked from the map drawn in `area`, which stays as it is.
    pub fn select_on_map(&mut self, row: usize, area: Rect) {
        let view = self.map_viewport(area);
        self.select(row);
        self.map_center = view
            .filter(|view| self.map_zoom > 0 || view.is_cropped())
            .map(|view| view.center());
    }

    /// Select the row above.
    pub fn focus_up(&mut self) {
        self.select(self.selected_zone.saturating_sub(1));
    }

    /// Select the row below.
    pub fn focus_down(&mut self) {
        self.select(self.selected_zone + 1);
    }

    /// Advance to the next sort mode, keeping the same place selected.
    pub fn cycle_sort_mode(&mut self) {
        self.session.sort_mode = self.session.sort_mode.next();
        self.status = None;
        self.recompute_display_order(self.selected_index());
        self.autosave();
    }

    /// Make the selected place home, or clear it if it already is.
    pub fn toggle_home(&mut self) {
        let Some(zone) = self.selected_place() else {
            return;
        };
        let (home, message) = if self.is_home(zone) {
            (None, "Home cleared: using this computer's zone".to_string())
        } else {
            let home = Place {
                name: zone.place.name.clone(),
                ..Place::new(&zone.place.zone)
            };
            (Some(home), format!("Home is now {}", zone.label))
        };
        self.session.home = home;
        self.status = Some(message);
        if let Err(error) = self.rebuild() {
            self.status = Some(error.to_string());
        }
        self.autosave();
    }

    /// Open the "Add Zone" picker.
    pub fn open_add_zone(&mut self) {
        self.status = None;
        self.show_help = false;
        self.modal = Some(Modal::AddZone {
            input: String::new(),
            results: matches(""),
            selected: 0,
            scroll_offset: 0,
            online: OnlineSearch::NotAsked,
        });
    }

    /// Open the go-to box.
    pub fn open_goto(&mut self) {
        self.status = None;
        self.show_help = false;
        self.modal = Some(Modal::GoTo {
            input: String::new(),
            error: None,
        });
    }

    /// Move the selection cursor up in the zone picker list.
    pub fn picker_up(&mut self) {
        if let Some(Modal::AddZone { selected, .. } | Modal::Alerts { selected }) = &mut self.modal
        {
            *selected = selected.saturating_sub(1);
        }
    }

    /// Move the selection cursor down in the zone picker list.
    pub fn picker_down(&mut self) {
        let (count, selected) = match &mut self.modal {
            Some(Modal::AddZone {
                results, selected, ..
            }) => (results.len(), selected),
            Some(Modal::Alerts { selected }) => {
                (self.session.alerts.len() + self.timers.len(), selected)
            }
            _ => return,
        };
        *selected = (*selected + 1).min(count.saturating_sub(1));
    }

    /// Move the active pane's selection up in the Edit Window modal (wraps around).
    pub fn edit_window_up(&mut self) {
        self.edit_window_move(TIME_SLOTS.len() - 1);
    }

    /// Move the active pane's selection down in the Edit Window modal (wraps around).
    pub fn edit_window_down(&mut self) {
        self.edit_window_move(1);
    }

    fn edit_window_move(&mut self, by: usize) {
        if let Some(Modal::EditWindow {
            active_pane,
            start_selected,
            end_selected,
            ..
        }) = &mut self.modal
        {
            let selected = match active_pane {
                Pane::Start => start_selected,
                Pane::End => end_selected,
            };
            *selected = (*selected + by) % TIME_SLOTS.len();
        }
    }

    /// Toggle focus between the Start and End panes in the Edit Window modal.
    pub fn edit_window_switch_pane(&mut self) {
        if let Some(Modal::EditWindow { active_pane, .. }) = &mut self.modal {
            *active_pane = match active_pane {
                Pane::Start => Pane::End,
                Pane::End => Pane::Start,
            };
        }
    }

    /// Add or remove a working day in the Edit Window modal.
    pub fn edit_window_toggle_day(&mut self, day: Weekday) {
        if let Some(Modal::EditWindow { days, .. }) = &mut self.modal {
            days.toggle(day);
        }
    }

    /// Open the working-hours editor for the selected place.
    pub fn open_edit_window(&mut self) {
        let Some(zone) = self.selected_place() else {
            return;
        };
        let WorkWindow {
            start_minute,
            end_minute,
        } = zone.schedule.hours.outline();
        let slot = |minute: u16| time_slot_index_for_time((minute / 60) as u8, (minute % 60) as u8);
        let (start, end) = (slot(start_minute), slot(end_minute));
        self.modal = Some(Modal::EditWindow {
            zone_index: self.selected_index(),
            active_pane: Pane::Start,
            start_selected: start,
            start_scroll_offset: start.saturating_sub(3),
            end_selected: end,
            end_scroll_offset: end.saturating_sub(3),
            days: zone.schedule.days,
            hours: zone.schedule.hours.clone(),
        });
        self.status = None;
        self.show_help = false;
    }

    /// Type a character into the open modal.
    pub fn push_modal_char(&mut self, ch: char) {
        self.edit_modal_text(|input| input.push(ch));
    }

    /// Delete the last character typed into the open modal.
    pub fn pop_modal_char(&mut self) {
        self.edit_modal_text(|input| {
            input.pop();
        });
    }

    fn edit_modal_text(&mut self, edit: impl FnOnce(&mut String)) {
        match &mut self.modal {
            Some(Modal::AddZone {
                input,
                results,
                selected,
                scroll_offset,
                online,
            }) => {
                edit(input);
                *online = OnlineSearch::NotAsked;
                *results = matches(input);
                *selected = 0;
                *scroll_offset = 0;
            }
            Some(
                Modal::GoTo { input, error }
                | Modal::NewAlert { input, error }
                | Modal::Follow { input, error },
            ) => {
                edit(input);
                *error = None;
            }
            Some(Modal::EditWindow { .. } | Modal::Alerts { .. }) | None => {}
        }
    }

    /// Dismiss the current modal without applying changes.
    pub fn cancel_modal(&mut self) {
        self.status = None;
        self.modal = match self.modal {
            Some(Modal::NewAlert { .. }) => Some(Modal::Alerts { selected: 0 }),
            _ => None,
        };
    }

    /// Apply the open modal and close it. On error it stays open for a retry.
    pub fn submit_modal(&mut self) -> Result<()> {
        // What is listed is about to be replaced.
        if let Some(Modal::AddZone {
            online: OnlineSearch::Waiting(_),
            ..
        }) = self.modal
        {
            return Ok(());
        }
        let mut modal = self.modal.take().ok_or_else(|| anyhow!("no modal open"))?;
        let result = match &mut modal {
            Modal::AddZone {
                input,
                results,
                selected,
                ..
            } => {
                let (name, target) = split_name(input);
                match results.get(*selected) {
                    // An offset such as UTC-5 is a zone in its own right.
                    Some(candidate) if !matches!(parse_zone(target), Ok(ZoneHandle::Fixed(_))) => {
                        let mut place = candidate.place();
                        if let Some(name) = name {
                            place.name = Some(name.to_string());
                        }
                        self.add_place(place)
                    }
                    _ => match Place::parse(input) {
                        Ok(place) => self.add_place(place),
                        Err(error) => Err(error.into()),
                    },
                }
            }
            Modal::EditWindow {
                zone_index,
                start_selected,
                end_selected,
                days,
                hours,
                ..
            } => {
                let minute = |slot: usize| {
                    let (hour, minute) = TIME_SLOTS[slot];
                    u16::from(hour) * 60 + u16::from(minute)
                };
                // Times between two slots stay as they are unless they are moved.
                let slot = |at: u16| time_slot_index_for_time((at / 60) as u8, (at % 60) as u8);
                let mut outline = hours.outline();
                if slot(outline.start_minute) != *start_selected {
                    outline.start_minute = minute(*start_selected);
                }
                if slot(outline.end_minute) != *end_selected {
                    outline.end_minute = minute(*end_selected);
                }
                let hours = hours.with_outline(outline);
                self.update_schedule(*zone_index, hours, *days)
            }
            Modal::GoTo { input, error } => {
                match parse_goto(input, self.instant(), &self.model.home) {
                    Ok(pinned) => self.look_at(pinned),
                    Err(problem) => {
                        *error = Some(problem.to_string());
                        self.modal = Some(modal);
                    }
                }
                return Ok(());
            }
            Modal::NewAlert { input, error } => {
                let selected = self.selected_place().map(|zone| &zone.place);
                match parse_request(input, self.own_places(), selected) {
                    Ok(Request::Alert(alert)) => {
                        if !self.session.alerts.contains(&alert) {
                            self.session.alerts.push(alert);
                            self.save_alerts();
                        }
                        let selected = self.session.alerts.len() - 1;
                        self.modal = Some(Modal::Alerts { selected });
                    }
                    Ok(Request::Timer(minutes)) => {
                        let ends = Timestamp::now() + SignedDuration::from_mins(minutes);
                        self.timers.push(Timer { ends, minutes });
                        let selected = self.session.alerts.len() + self.timers.len() - 1;
                        self.modal = Some(Modal::Alerts { selected });
                    }
                    Err(problem) => {
                        *error = Some(problem.to_string());
                        self.modal = Some(modal);
                    }
                }
                return Ok(());
            }
            Modal::Follow { input, error } => {
                match parse_time_of_day(input) {
                    Ok(time) => self.set_ambient_map(AmbientMap::Follow, time),
                    Err(_) => {
                        *error = Some("Try 09:00 or 3pm".to_string());
                        self.modal = Some(modal);
                    }
                }
                return Ok(());
            }
            Modal::Alerts { .. } => return Ok(()),
        };
        if result.is_err() {
            self.modal = Some(modal);
        }
        result
    }

    /// Add a place below the selected row and select it.
    pub fn add_place(&mut self, place: Place) -> Result<()> {
        let identity = place.identity()?;
        if self
            .session
            .places
            .iter()
            .any(|existing| existing.identity().is_ok_and(|other| other == identity))
        {
            bail!("already on the list: {}", place.label());
        }

        let insert_at = (self.selected_index() + 1).min(self.session.places.len());
        let mut session = self.session.clone();
        session.places.insert(insert_at, place);
        self.apply_session(session, insert_at)?;
        self.map_center = None;
        self.status = None;
        self.autosave();
        Ok(())
    }

    /// Remove the selected place. The last one stays.
    pub fn remove_selected(&mut self) -> Result<()> {
        if self.session.places.len() <= 1 {
            bail!("The last place can't be removed");
        }
        let mut session = self.session.clone();
        let removed = session.places.remove(self.selected_index());
        if session
            .home
            .as_ref()
            .is_some_and(|home| same_place(home, &removed))
        {
            session.home = None;
        }
        let row = self.selected_zone;
        self.apply_session(session, 0)?;
        self.select(row);
        self.autosave();
        Ok(())
    }

    /// Move the selected place up the list (Manual sort only).
    pub fn move_up(&mut self) {
        self.move_selected(self.selected_zone.checked_sub(1));
    }

    /// Move the selected place down the list (Manual sort only).
    pub fn move_down(&mut self) {
        self.move_selected(Some(self.selected_zone + 1));
    }

    /// In Manual sort, rows and `session.places` share one order.
    fn move_selected(&mut self, target: Option<usize>) {
        if self.session.sort_mode != SortMode::Manual {
            self.status = Some(MOVE_NEEDS_MANUAL_SORT.to_string());
            return;
        }
        self.status = None;
        let Some(target) = target.filter(|&row| row < self.session.places.len()) else {
            return;
        };
        let mut session = self.session.clone();
        session.places.swap(self.selected_zone, target);
        if let Err(error) = self.apply_session(session, target) {
            self.status = Some(error.to_string());
            return;
        }
        self.autosave();
    }

    /// Set the hours and days of the place at `index` in the manual order. Values
    /// that match the defaults are left unset, so they follow later changes to them.
    pub fn update_schedule(
        &mut self,
        index: usize,
        hours: WorkHours,
        days: Weekdays,
    ) -> Result<()> {
        let mut session = self.session.clone();
        let place = &mut session.places[index];
        place.hours = (hours != session.default_window).then_some(hours);
        place.days = (days != session.default_days).then_some(days);
        self.apply_session(session, index)?;
        self.status = None;
        self.autosave();
        Ok(())
    }

    /// Save everything, including a list given on the command line and the view on
    /// screen, and keep saving from here on.
    pub fn save(&mut self) -> Result<()> {
        let view = self.view;
        let places = self.own_places().to_vec();
        if let Some(store) = &mut self.store {
            store.update(|file| {
                record(&self.session, places, file);
                file.general.default_view = Some(view);
            })?;
            store.session_only = false;
        }
        Ok(())
    }

    /// Save an edit, unless the list belongs to this session only.
    fn autosave(&mut self) {
        let places = self.own_places().to_vec();
        let Some(store) = &mut self.store else {
            return;
        };
        if store.session_only {
            self.status = Some(SESSION_ONLY.to_string());
        } else if let Err(error) = store.update(|file| record(&self.session, places, file)) {
            self.status = Some(format!("{error:#}"));
        }
    }

    /// Save a setting. Unlike [`autosave`](Self::autosave) this leaves the places
    /// alone, so it also applies when they came from the command line.
    fn keep_setting(&mut self, change: impl FnOnce(&mut FileConfig)) {
        if let Some(store) = &mut self.store
            && let Err(error) = store.update(change)
        {
            self.status = Some(format!("{error:#}"));
        }
    }

    /// Index of the selected place in `session.places` and `model.zones`.
    pub fn selected_index(&self) -> usize {
        self.display_order
            .get(self.selected_zone)
            .copied()
            .unwrap_or(0)
    }

    /// Rebuild the model for the current session and instant.
    fn rebuild(&mut self) -> Result<()> {
        self.apply_session(self.session.clone(), self.selected_index())
    }

    /// Replace the session and rebuild, selecting the place at index `selected`.
    fn apply_session(&mut self, session: SessionConfig, selected: usize) -> Result<()> {
        self.model = ComparisonModel::build(session, self.instant())?;
        self.session = self.model.session().clone();
        self.recompute_display_order(selected);
        Ok(())
    }

    fn recompute_display_order(&mut self, selected: usize) {
        self.display_order = compute_display_order(
            &self.model.zones,
            self.session.sort_mode,
            self.model.instant,
        );
        self.selected_zone = self
            .display_order
            .iter()
            .position(|&index| index == selected)
            .unwrap_or(0);
    }
}

/// Copy the parts of the session the user edits into the config file.
fn record(session: &SessionConfig, places: Vec<Place>, file: &mut FileConfig) {
    file.places = places;
    file.home.clone_from(&session.home);
    file.general.sort_mode = Some(session.sort_mode);
}

fn same_place(a: &Place, b: &Place) -> bool {
    matches!((a.identity(), b.identity()), (Ok(a), Ok(b)) if a == b)
}
