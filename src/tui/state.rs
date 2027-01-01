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
use crate::core::goto::parse_goto;
use crate::core::model::{
    ComparisonModel, FULL_NIGHT_SHADE, MapLabels, ResolvedZone, SessionConfig, SortMode, ViewMode,
    compute_display_order,
};
use crate::core::place::{Place, split_name};
use crate::core::timezones::{ZoneHandle, parse_zone};
use crate::core::windows::{Weekdays, WorkWindow};
use crate::tui::forms::{Modal, Pane, TIME_SLOTS, matches, time_slot_index_for_time};
use crate::tui::map::locations::locate_place;
use crate::tui::map::viewport::{Viewport, ZOOMS};

/// Shown when a move is attempted while the list is sorted automatically.
const MOVE_NEEDS_MANUAL_SORT: &str = "Places only move in Manual sort (press o to change)";
/// Shown when an edit is not saved because the list came from the command line.
const SESSION_ONLY: &str = "Not saved: these places are for this session (press s to keep them)";
/// How much one press changes the night shading, in percent.
const NIGHT_SHADE_STEP: u8 = 25;
/// Hours shown at each step of zooming in on the timeline.
const TIMELINE_ZOOMS: [u16; 4] = [12, 6, 3, 1];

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
    /// Where the map has been moved to, as latitude and longitude. `None` keeps the
    /// selected place in the middle.
    pub map_center: Option<(f64, f64)>,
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
            show_clock_changes: false,
            show_keys: true,
            timeline_hours: None,
            map_zoom: 0,
            map_center: None,
            status: None,
            modal: None,
            display_order,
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
        let Some(&hours) = presets.get(next) else {
            return;
        };
        session.default_window = hours;
        if let Err(error) = self.apply_session(session, self.selected_index()) {
            self.status = Some(error.to_string());
            return;
        }
        let clock = |minute: u16| {
            let time = Time::constant((minute / 60) as i8, (minute % 60) as i8, 0, 0);
            self.session.clock.time(time)
        };
        let (start, end) = (clock(hours.start_minute), clock(hours.end_minute));
        let kept = match own {
            0 => String::new(),
            1 => " · 1 place keeps its own".to_string(),
            own => format!(" · {own} places keep their own"),
        };
        self.status = Some(format!("Working hours: {start}–{end}{kept}"));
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

    /// The part of the world that a map drawn in `area` shows.
    pub fn map_viewport(&self, area: Rect) -> Option<Viewport> {
        let center = self.map_center.or_else(|| {
            let location = locate_place(self.selected_place()?, self.instant());
            Some((location.lat, location.lon))
        });
        Viewport::fit(area, ZOOMS[self.map_zoom], center.unwrap_or_default())
    }

    /// Zoom the map drawn in `area` in or out. What is under the cell `at` stays
    /// there; without one, the middle does.
    pub fn zoom_map(&mut self, area: Rect, closer: bool, at: Option<(u16, u16)>) {
        let Some(before) = self.map_viewport(area) else {
            return;
        };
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
        let center = self.map_viewport(area).map(|view| view.center());
        self.select(row);
        self.map_center = center.filter(|_| self.map_zoom > 0);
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
        if let Some(Modal::AddZone { selected, .. }) = &mut self.modal {
            *selected = selected.saturating_sub(1);
        }
    }

    /// Move the selection cursor down in the zone picker list.
    pub fn picker_down(&mut self) {
        if let Some(Modal::AddZone {
            results, selected, ..
        }) = &mut self.modal
        {
            let last = results.len().saturating_sub(1);
            *selected = (*selected + 1).min(last);
        }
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
        } = zone.schedule.window;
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
            }) => {
                edit(input);
                *results = matches(input);
                *selected = 0;
                *scroll_offset = 0;
            }
            Some(Modal::GoTo { input, error }) => {
                edit(input);
                *error = None;
            }
            Some(Modal::EditWindow { .. }) | None => {}
        }
    }

    /// Dismiss the current modal without applying changes.
    pub fn cancel_modal(&mut self) {
        self.status = None;
        self.modal = None;
    }

    /// Apply the open modal and close it. On error it stays open for a retry.
    pub fn submit_modal(&mut self) -> Result<()> {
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
                ..
            } => {
                let minute = |slot: usize| {
                    let (hour, minute) = TIME_SLOTS[slot];
                    u16::from(hour) * 60 + u16::from(minute)
                };
                let hours = WorkWindow {
                    start_minute: minute(*start_selected),
                    end_minute: minute(*end_selected),
                };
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
        hours: WorkWindow,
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
        if let Some(store) = &mut self.store {
            store.update(|file| {
                record(&self.session, file);
                file.general.default_view = Some(view);
            })?;
            store.session_only = false;
        }
        Ok(())
    }

    /// Save an edit, unless the list belongs to this session only.
    fn autosave(&mut self) {
        let Some(store) = &mut self.store else {
            return;
        };
        if store.session_only {
            self.status = Some(SESSION_ONLY.to_string());
        } else if let Err(error) = store.update(|file| record(&self.session, file)) {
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
fn record(session: &SessionConfig, file: &mut FileConfig) {
    file.places.clone_from(&session.places);
    file.home.clone_from(&session.home);
    file.general.sort_mode = Some(session.sort_mode);
}

fn same_place(a: &Place, b: &Place) -> bool {
    matches!((a.identity(), b.identity()), (Ok(a), Ok(b)) if a == b)
}
