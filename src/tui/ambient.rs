//! The ambient view: a big clock that goes through the places, over a map that turns
//! to each of them.
//!
//! [`Ambient`] says which place is featured and where the map is at any moment. The
//! map always eases from where it was to where it should be, whatever made it move.

use jiff::{SignedDuration, Timestamp};

use crate::core::model::AmbientMap;
use crate::core::timezones::ZoneHandle;
use crate::core::weather::Spot;
use crate::tui::map::locations::{locate, locate_place, wrap_lon};
use crate::tui::state::AppState;
use crate::tui::weather::spot;

/// How long home is featured, and then each of the others.
const HOME_TIME: SignedDuration = SignedDuration::from_secs(30);
const PLACE_TIME: SignedDuration = SignedDuration::from_secs(12);
/// How long the map takes to turn to another place.
const TURN_TIME: f64 = 2.0;
/// Degrees that a drifting map moves west each second: once round in 16 minutes.
const DRIFT: f64 = 0.375;
/// How long the keys stay on screen after one is pressed.
const KEYS_TIME: SignedDuration = SignedDuration::from_secs(8);

/// Something whose time can be featured.
#[derive(Debug, Clone)]
pub struct Entry {
    pub label: String,
    pub zone: ZoneHandle,
    /// Row in the table, or `None` for a home that is not on the list.
    pub row: Option<usize>,
    /// Where to ask for the weather.
    pub spot: Option<Spot>,
    lon: f64,
}

/// Home first, then every other place in the order of the table.
pub fn entries(state: &AppState) -> Vec<Entry> {
    let instant = state.now_utc;
    let home = &state.model.home;
    let mut entries: Vec<Entry> = (0..)
        .zip(&state.display_order)
        .map(|(row, &index)| {
            let zone = &state.model.zones[index];
            let location = locate_place(zone, instant);
            Entry {
                label: zone.label.clone(),
                zone: zone.handle.clone(),
                row: Some(row),
                spot: spot(&location),
                lon: location.lon,
            }
        })
        .collect();
    let listed = state
        .display_order
        .iter()
        .position(|&index| state.is_home(&state.model.zones[index]))
        .or_else(|| entries.iter().position(|entry| entry.zone == *home));
    let first = match listed {
        Some(index) => entries.remove(index),
        None => {
            let location = locate(home, instant);
            Entry {
                label: state.model.home_label.clone(),
                zone: home.clone(),
                row: None,
                spot: spot(&location),
                lon: location.lon,
            }
        }
    };
    entries.insert(0, first);
    entries
}

/// What the ambient view shows, and since when.
#[derive(Debug, Clone)]
pub struct Ambient {
    now: Timestamp,
    /// Index into [`entries`].
    featured: usize,
    /// When to feature the next place, or `None` to hold this one.
    next_at: Option<Timestamp>,
    /// Longitude in the middle of the map when it last began to turn, and when.
    from: f64,
    turned_at: Timestamp,
    keys_until: Timestamp,
}

impl Ambient {
    /// Start with home, for a map that now has `middle` in the middle.
    pub fn new(now: Timestamp, middle: f64) -> Self {
        Self {
            now,
            featured: 0,
            next_at: Some(now + HOME_TIME),
            from: middle,
            turned_at: now,
            keys_until: now + KEYS_TIME,
        }
    }

    pub fn now(&self) -> Timestamp {
        self.now
    }

    /// Index of the featured entry among `count` of them.
    pub fn featured(&self, count: usize) -> usize {
        self.featured % count.max(1)
    }

    /// Whether the featured place changes by itself.
    pub fn is_cycling(&self) -> bool {
        self.next_at.is_some()
    }

    pub fn shows_keys(&self) -> bool {
        self.now < self.keys_until
    }

    /// Show the keys for a while.
    pub fn show_keys(&mut self) {
        self.keys_until = self.now + KEYS_TIME;
    }

    /// Hold the next or previous entry.
    pub fn step(&mut self, forward: bool, state: &AppState) {
        let entries = entries(state);
        let by = if forward { 1 } else { entries.len() - 1 };
        self.turn(state, &entries, |ambient| {
            ambient.featured = (ambient.featured(entries.len()) + by) % entries.len();
            ambient.next_at = None;
        });
    }

    /// Begin again with home, as for a new list of places.
    pub fn restart(&mut self) {
        self.featured = 0;
        self.next_at = Some(self.now + HOME_TIME);
    }

    /// Go through the places again.
    pub fn resume(&mut self) {
        self.next_at = Some(self.now + PLACE_TIME);
    }

    /// Make a change that moves the map, which eases over from where it is. `state`
    /// has the settings from before it.
    pub fn turn(&mut self, state: &AppState, entries: &[Entry], change: impl FnOnce(&mut Self)) {
        self.from = self.middle(state, entries);
        self.turned_at = self.now;
        change(self);
    }

    /// Move on to `now`. Returns whether that changes what is on screen.
    pub fn tick(&mut self, now: Timestamp, state: &AppState) -> bool {
        let entries = entries(state);
        let was_turning = self.is_turning(state, &entries);
        let new_second = self.now.as_second() != now.as_second();
        self.now = now;
        let is_next = self.next_at.is_some_and(|at| at <= now);
        if is_next {
            self.turn(state, &entries, |ambient| {
                ambient.featured = (ambient.featured(entries.len()) + 1) % entries.len();
                let time = if ambient.featured == 0 {
                    HOME_TIME
                } else {
                    PLACE_TIME
                };
                ambient.next_at = Some(now + time);
            });
        }
        new_second || is_next || was_turning
    }

    /// Longitude in the middle of the map.
    pub fn middle(&self, state: &AppState, entries: &[Entry]) -> f64 {
        let share = (self.turning_for() / TURN_TIME).clamp(0.0, 1.0);
        let eased = share * share * (3.0 - 2.0 * share);
        wrap_lon(self.from + self.turn_left(state, entries) * eased)
    }

    /// Whether the map is on its way somewhere.
    pub fn is_turning(&self, state: &AppState, entries: &[Entry]) -> bool {
        self.turning_for() < TURN_TIME && self.turn_left(state, entries).abs() > 0.1
    }

    fn turning_for(&self) -> f64 {
        self.now.duration_since(self.turned_at).as_secs_f64()
    }

    /// Degrees from where the map started to where it should be, the short way round.
    fn turn_left(&self, state: &AppState, entries: &[Entry]) -> f64 {
        let goal = match state.session.ambient_map {
            AmbientMap::Drift => {
                let place = &entries[self.featured(entries.len())];
                let drifting_for = (self.turning_for() - TURN_TIME).max(0.0);
                place.lon - drifting_for * DRIFT
            }
            AmbientMap::Still => 0.0,
            AmbientMap::Follow => {
                // The sun's time: 15 degrees to the hour.
                let time = state.session.ambient_follow;
                let wanted = f64::from(time.hour()) + f64::from(time.minute()) / 60.0;
                let utc = self.now.as_second().rem_euclid(86_400) as f64 / 3600.0;
                (wanted - utc) * 15.0
            }
        };
        wrap_lon(goal - self.from)
    }
}
