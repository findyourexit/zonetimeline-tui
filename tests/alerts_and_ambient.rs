//! Stock exchanges, alerts and the ambient view.

mod support;

use crossterm::event::{KeyCode, KeyEvent};
use jiff::{SignedDuration, Timestamp};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use zonetimeline_tui::config::{ConfigSource, FileConfig, Store, load_file_config};
use zonetimeline_tui::core::exchanges::EXCHANGES;
use zonetimeline_tui::core::model::AmbientMap;
use zonetimeline_tui::tui::ambient::entries;
use zonetimeline_tui::tui::input::Input;
use zonetimeline_tui::tui::palette::{Capability, Palette};
use zonetimeline_tui::tui::state::AppState;
use zonetimeline_tui::tui::view::render_to_buffer_with_palette;

const ZONES: [&str; 3] = ["Asia/Tokyo", "Europe/London", "America/New_York"];

fn at(text: &str) -> Timestamp {
    text.parse().unwrap()
}

fn seconds(count: i64) -> SignedDuration {
    SignedDuration::from_secs(count)
}

struct App {
    state: AppState,
    input: Input,
}

impl App {
    fn at(now: Timestamp) -> Self {
        Self {
            state: support::state_at(support::session_with(&ZONES), now),
            input: Input::default(),
        }
    }

    fn press(&mut self, code: KeyCode) -> bool {
        self.input.key(&mut self.state, KeyEvent::from(code))
    }

    fn keys(&mut self, keys: &str) {
        for key in keys.chars() {
            assert!(!self.press(KeyCode::Char(key)));
        }
    }

    fn add_alert(&mut self, text: &str) {
        self.keys("An");
        self.keys(text);
        self.press(KeyCode::Enter);
        self.press(KeyCode::Esc);
    }

    fn screen(&self, w: u16, h: u16) -> String {
        let area = Rect::new(0, 0, w, h);
        let mut buffer = Buffer::empty(area);
        let palette = Palette::new(Capability::Monochrome);
        render_to_buffer_with_palette(&mut buffer, area, &self.state, &palette);
        let rows = buffer.content.chunks(w.into());
        rows.map(|row| row.iter().map(|cell| cell.symbol()).collect::<String>() + "\n")
            .collect()
    }

    /// Longitude in the middle of the ambient map.
    fn middle(&self) -> f64 {
        let ambient = self.state.ambient.as_ref().unwrap();
        ambient.middle(&self.state, &entries(&self.state))
    }

    fn featured(&self) -> String {
        let entries = entries(&self.state);
        let ambient = self.state.ambient.as_ref().unwrap();
        entries[ambient.featured(entries.len())].label.clone()
    }
}

#[test]
fn exchanges_take_the_place_of_the_list_and_give_it_back() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.toml");
    let source = ConfigSource::new(Some(path.clone()), path);
    let mut app = App::at(support::fixed_now());
    app.state.store = Some(Store::new(source.clone(), FileConfig::default(), false));
    app.keys("j");
    let (places, selected) = (app.state.session.places.clone(), app.state.selected_index());

    app.keys("M");
    assert_eq!(app.state.model.zones.len(), EXCHANGES.len());
    let screen = app.screen(120, 40);
    for text in ["NYSE New York", "open", "closed", "public holidays"] {
        assert!(screen.contains(text), "{text}: {screen}");
    }
    assert!(!screen.contains("core"), "{screen}");
    assert!(!screen.contains("a add"), "{screen}");

    // Nothing done here touches the list, on screen or in the file.
    app.keys("xaeJKw*");
    assert!(app.state.modal.is_none());
    assert_eq!(app.state.model.zones.len(), EXCHANGES.len());
    app.keys("os");
    assert_eq!(load_file_config(&source).unwrap().places, places);

    app.keys("M");
    assert_eq!(app.state.session.places, places);
    assert_eq!(app.state.session.shoulder_hours, 1);
    assert_eq!(app.state.selected_index(), selected);
}

#[test]
fn lunch_breaks_close_an_exchange() {
    // 12:00 in Tokyo on Thursday 2 April 2026.
    let mut app = App::at(at("2026-04-02T03:00:00Z"));
    app.keys("M");
    let status = |app: &App| {
        let zones = &app.state.model.zones;
        let tokyo = zones.iter().find(|zone| zone.label == "TSE Tokyo");
        tokyo.unwrap().availability(app.state.now_utc, 0).name()
    };
    assert_eq!(status(&app), "off");
    app.state.refresh_now(at("2026-04-02T03:30:00Z")).unwrap();
    assert_eq!(status(&app), "core");
}

#[test]
fn alerts_ring_once_and_wait_to_be_seen() {
    let mut app = App::at(at("2026-04-01T23:58:10Z"));
    app.add_alert("9am tokyo");
    app.add_alert("open tokyo");
    app.add_alert("open TSE");
    app.add_alert("9am london");
    assert_eq!(app.state.session.alerts.len(), 4);
    assert!(app.state.due_alerts(at("2026-04-01T23:59:59Z")).is_empty());
    assert_eq!(
        app.state.due_alerts(at("2026-04-02T00:00:00Z")),
        ["09:00 in Tokyo", "Work starts in Tokyo", "TSE Tokyo opens"]
    );
    assert!(app.state.due_alerts(at("2026-04-02T00:00:01Z")).is_empty());
    for (w, h) in [(100, 30), (30, 6)] {
        assert!(app.screen(w, h).contains("09:00 in Tokyo"), "{w}x{h}");
    }

    // Esc only puts the message away.
    app.state.focus = true;
    app.press(KeyCode::Esc);
    assert!(app.state.ringing.is_empty() && app.state.focus);
}

#[test]
fn alerts_missed_while_asleep_are_dropped_but_timers_are_not() {
    let mut app = App::at(at("2026-04-01T23:58:00Z"));
    app.add_alert("9am tokyo");
    app.add_alert("in 25m");
    app.state.timers[0].ends = at("2026-04-02T00:20:00Z");
    assert_eq!(
        app.state.due_alerts(at("2026-04-02T06:00:00Z")),
        ["25m timer finished"]
    );
    assert!(app.state.timers.is_empty());
    // A few minutes late still counts.
    let mut app = App::at(at("2026-04-01T23:58:00Z"));
    app.add_alert("9am tokyo");
    assert_eq!(app.state.due_alerts(at("2026-04-02T00:03:00Z")).len(), 1);
    // So does a clock that was set back.
    assert!(app.state.due_alerts(at("2026-04-01T12:00:00Z")).is_empty());
}

#[test]
fn alerts_are_saved_and_timers_are_not() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.toml");
    std::fs::write(&path, "# mine\nversion = 2\n\n[[places]]\nzone = \"UTC\"\n").unwrap();
    let source = ConfigSource::new(Some(path.clone()), path.clone());
    let file = load_file_config(&source).unwrap();
    let mut app = App::at(support::fixed_now());
    app.state.store = Some(Store::new(source.clone(), file, false));
    app.add_alert("9am tokyo");
    app.add_alert("close nyse");
    app.add_alert("in 10m");
    let saved = || {
        let list = load_file_config(&source).unwrap().alerts.list;
        list.iter()
            .map(|alert| alert.to_string())
            .collect::<Vec<_>>()
    };
    assert_eq!(saved(), ["09:00 Tokyo=Asia/Tokyo", "close NYSE"]);
    assert!(
        std::fs::read_to_string(&path)
            .unwrap()
            .starts_with("# mine")
    );

    let screen = {
        app.keys("A");
        app.screen(100, 30)
    };
    for text in [
        "09:00 in Tokyo",
        "NYSE New York closes",
        "Timer:",
        "while ztl is open",
    ] {
        assert!(screen.contains(text), "{text}: {screen}");
    }
    app.keys("xxx");
    assert!(saved().is_empty() && app.state.timers.is_empty());
    app.keys("x");
    app.press(KeyCode::Esc);
    assert!(app.state.modal.is_none());
}

#[test]
fn a_bad_alert_keeps_the_box_open_with_a_reason() {
    let mut app = App::at(support::fixed_now());
    app.keys("Ansoon");
    app.press(KeyCode::Enter);
    assert!(app.screen(100, 30).contains("Try 9am Tokyo"));
    assert!(app.state.session.alerts.is_empty());
}

#[test]
fn the_ambient_clock_goes_through_the_places() {
    let start = at("2026-04-01T12:30:00Z");
    let mut app = App::at(start);
    app.keys("V");
    let order: Vec<String> = entries(&app.state).into_iter().map(|e| e.label).collect();
    assert_eq!(order.len(), 4, "home is UTC, which is not on the list");
    let mut seen = Vec::new();
    for second in 0..=70 {
        app.state.tick_ambient(start + seconds(second));
        if seen.last() != Some(&app.featured()) {
            seen.push(app.featured());
        }
    }
    let round: Vec<String> = order.iter().cloned().chain([order[0].clone()]).collect();
    assert_eq!(seen, round, "30 seconds of home, then 12 of each");

    app.press(KeyCode::Right);
    app.state.tick_ambient(start + seconds(1000));
    assert_eq!(app.featured(), order[1], "held");
    app.keys(" ");
    app.state.tick_ambient(start + seconds(1012));
    assert_eq!(app.featured(), order[2]);
    app.press(KeyCode::Esc);
    assert!(app.state.ambient.is_none());
}

#[test]
fn the_map_eases_to_each_place_and_then_drifts_west() {
    let start = at("2026-04-01T12:30:00Z");
    let mut app = App::at(start);
    app.keys("V");
    app.state.tick_ambient(start + seconds(10));
    // Go to New York, which is a long way from home in UTC.
    while app.featured() != "New York" {
        app.press(KeyCode::Right);
    }
    let from = app.middle();
    let mut last = from;
    let mut steps = Vec::new();
    for frame in 1..=50 {
        let now = start + seconds(10) + SignedDuration::from_millis(frame * 40);
        assert!(app.state.tick_ambient(now), "every frame is drawn");
        let middle = app.middle();
        steps.push((last - middle).abs());
        assert!(middle <= last, "straight there: {last} to {middle}");
        last = middle;
    }
    assert!((last - -74.0).abs() < 1.0, "arrived at {last}");
    // No jump, and a gentle start and end.
    let most = steps.iter().copied().fold(0.0, f64::max);
    assert!(most < (from - last).abs() / 20.0, "{steps:?}");
    assert!(steps[0] < most / 4.0 && steps[49] < most / 4.0, "{steps:?}");

    app.state.tick_ambient(start + seconds(32));
    assert!(!app.state.ambient_is_turning());
    assert!(app.middle() < last - 2.0 && app.middle() > last - 10.0);
}

#[test]
fn the_map_turns_the_short_way_round() {
    let start = at("2026-04-01T12:30:00Z");
    let mut app = App::at(start);
    app.state.session.ambient_map = AmbientMap::Follow;
    app.keys("V");
    app.state.tick_ambient(start + seconds(3));
    // Noon by the sun at 12:30 UTC is just west of Greenwich.
    assert!((app.middle() - -7.5).abs() < 0.2, "{}", app.middle());
    app.keys("g23:50");
    app.press(KeyCode::Enter);
    for (second, expected) in [(4, -94.0), (6, 170.0)] {
        app.state.tick_ambient(start + seconds(second));
        if second == 6 {
            assert!((app.middle() - expected).abs() < 1.0, "{}", app.middle());
        } else {
            assert!(app.middle().abs() > 80.0, "{}", app.middle());
        }
    }
}

#[test]
fn what_the_map_does_is_saved_and_still_means_still() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.toml");
    let source = ConfigSource::new(Some(path.clone()), path);
    let start = at("2026-04-01T12:30:00Z");
    let mut app = App::at(start);
    app.state.store = Some(Store::new(source.clone(), FileConfig::default(), false));
    app.keys("Vm");
    let general = || load_file_config(&source).unwrap().general;
    assert_eq!(general().ambient_map, Some(AmbientMap::Still));
    app.state.tick_ambient(start + seconds(5));
    for second in 6..60 {
        app.state.tick_ambient(start + seconds(second));
        assert!(app.middle().abs() < 0.01);
        assert!(!app.state.ambient_is_turning());
    }
    app.keys("g7am");
    app.press(KeyCode::Enter);
    assert_eq!(general().ambient_map, Some(AmbientMap::Follow));
    assert_eq!(general().ambient_follow.as_deref(), Some("07:00"));
}

#[test]
fn the_ambient_view_draws_at_every_size() {
    let mut app = App::at(at("2026-04-01T12:30:45Z"));
    app.keys("V");
    for (w, h) in [
        (24, 4),
        (30, 10),
        (66, 12),
        (80, 24),
        (120, 40),
        (220, 70),
        (300, 20),
    ] {
        let screen = app.screen(w, h);
        assert!(screen.contains("UTC"), "{w}x{h}: {screen}");
        if h >= 10 {
            assert!(screen.contains('█'), "{w}x{h}: {screen}");
        } else {
            assert!(screen.contains("12:30:45"), "{w}x{h}: {screen}");
        }
    }
    app.keys("t");
    assert!(app.screen(120, 40).contains("pm"));
}
