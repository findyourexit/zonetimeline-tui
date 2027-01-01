//! The weather and searching for a city online, with answers made up here. Nothing in
//! these tests uses the network.

mod support;

use assert_cmd::Command;
use crossterm::event::{KeyCode, KeyEvent};
use jiff::{SignedDuration, Timestamp};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use zonetimeline_tui::config::{ConfigSource, FileConfig, Store, load_file_config};
use zonetimeline_tui::core::cities::FoundCity;
use zonetimeline_tui::core::place::Location;
use zonetimeline_tui::core::weather::{Spot, Weather, WeatherSetting};
use zonetimeline_tui::online::{Failure, Reply, Request};
use zonetimeline_tui::tui::input::Input;
use zonetimeline_tui::tui::palette::{Capability, Palette};
use zonetimeline_tui::tui::state::AppState;
use zonetimeline_tui::tui::view::render_to_buffer_with_palette;

const RAIN: Weather = Weather {
    celsius: 4.2,
    code: 61,
};

struct App {
    state: AppState,
    input: Input,
}

impl App {
    fn new(zones: &[&str]) -> Self {
        Self {
            state: support::state_at(support::session_with(zones), support::fixed_now()),
            input: Input::default(),
        }
    }

    fn press(&mut self, code: KeyCode) {
        assert!(!self.input.key(&mut self.state, KeyEvent::from(code)));
    }

    fn keys(&mut self, keys: &str) {
        for key in keys.chars() {
            self.press(KeyCode::Char(key));
        }
    }

    fn requests(&mut self) -> Vec<Request> {
        self.state.online_requests(support::fixed_now())
    }

    fn receive(&mut self, reply: Reply) {
        self.state.receive(reply, support::fixed_now());
    }

    /// Answer the request for the weather that is due.
    fn answer_weather(&mut self, answer: impl Fn(usize) -> Result<Vec<Weather>, Failure>) {
        let requests = self.requests();
        let [Request::Weather(spots)] = requests.as_slice() else {
            panic!("expected one request for the weather, got {requests:?}");
        };
        self.receive(Reply::Weather(spots.clone(), answer(spots.len())));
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
}

fn hobart(region: &str, zone: &str, lat: f64, lon: f64) -> FoundCity {
    FoundCity {
        name: "Hobart".to_string(),
        region: region.to_string(),
        country: "Somewhere".to_string(),
        zone: zone.to_string(),
        location: Location::new(lat, lon).unwrap(),
    }
}

#[test]
fn nothing_is_asked_for_until_the_weather_is_turned_on() {
    let mut app = App::new(&["Europe/London", "UTC", "Europe/London", "UTC+5:30"]);
    assert_eq!(app.requests(), []);
    assert!(!app.screen(160, 40).contains("Weather"));
    app.keys("W");
    assert!(app.state.status.as_ref().unwrap().contains("Open-Meteo"));
    // Only real places, each once, and only roughly where they are.
    let london = Spot::new(51.5, -0.1);
    assert_eq!(app.requests(), [Request::Weather(vec![london])]);
    assert_eq!(app.requests(), [], "one request at a time");
    app.keys("WW");
    assert_eq!(app.state.session.weather, WeatherSetting::Off);
    app.receive(Reply::Weather(vec![london], Ok(vec![RAIN])));
    assert!(!app.screen(160, 40).contains("rain"));
}

#[test]
fn the_weather_is_in_the_table_the_details_and_the_ambient_view() {
    let mut app = App::new(&["Europe/London", "America/New_York"]);
    app.keys("W");
    app.state.status = None;
    let waiting = app.screen(160, 40);
    assert!(waiting.contains("getting the weather…"), "{waiting}");
    app.answer_weather(|count| Ok(vec![RAIN; count]));

    let screen = app.screen(160, 40);
    assert_eq!(screen.matches("4° rain").count(), 2, "{screen}");
    assert!(
        screen
            .lines()
            .any(|line| line.contains("Weather") && line.contains("4°C rain")),
        "{screen}"
    );
    app.keys("W");
    app.state.status = None;
    assert!(app.screen(160, 40).contains("40°F rain"));

    // No room for the column, but the details still have it.
    let narrow = app.screen(80, 24);
    let heading = narrow
        .lines()
        .find(|line| line.contains("From Home"))
        .expect("From Home heading");
    assert!(!heading.contains("Weather"), "{narrow}");
    assert!(narrow.contains("40°F rain"), "{narrow}");

    // The weather stays that of now when looking at another time.
    app.press(KeyCode::Right);
    let pinned = app.screen(160, 40);
    assert!(pinned.contains("40°F rain now"), "{pinned}");
    assert!(pinned.contains("Now  "), "{pinned}");

    app.keys("V");
    app.press(KeyCode::Right);
    let ambient = app.screen(100, 40);
    assert!(ambient.contains("New York  40°F rain"), "{ambient}");
}

#[test]
fn the_ambient_view_asks_about_a_home_that_is_not_listed() {
    let mut session = support::session_with(&["Asia/Tokyo"]);
    session.home = Some(zonetimeline_tui::core::place::Place::new("Europe/London"));
    session.weather = WeatherSetting::Celsius;
    let mut app = App {
        state: support::state_at(session, support::fixed_now()),
        input: Input::default(),
    };
    app.keys("V");
    app.answer_weather(|count| {
        assert_eq!(count, 2);
        Ok(vec![RAIN; count])
    });
    assert!(app.screen(100, 40).contains("London  4°C rain"));
}

#[test]
fn a_failure_is_explained_and_old_weather_says_so() {
    let mut app = App::new(&["Europe/London"]);
    app.keys("W");
    app.state.status = None;
    app.answer_weather(|_| Err(Failure::new("no connection")));
    assert!(app.screen(160, 30).contains("no weather: no connection"));
    assert_eq!(app.requests(), [], "not again at once");

    let at = |minutes| support::fixed_now() + SignedDuration::from_mins(minutes);
    let ask = |app: &mut App, now: Timestamp, answer| {
        let requests = app.state.online_requests(now);
        let [Request::Weather(spots)] = requests.as_slice() else {
            panic!("{requests:?}");
        };
        app.state
            .receive(Reply::Weather(spots.clone(), answer), now);
    };
    ask(&mut app, at(1), Ok(vec![RAIN]));
    ask(&mut app, at(17), Err(Failure::new("no connection")));
    app.state.refresh_now(at(52)).unwrap();
    let screen = app.screen(120, 30);
    assert!(screen.contains("4°C rain 51m ago"), "{screen}");
}

#[test]
fn the_setting_is_saved_and_read_back() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.toml");
    let source = ConfigSource::new(Some(path.clone()), path.clone());
    let mut app = App::new(&["Europe/London"]);
    app.state.store = Some(Store::new(source.clone(), FileConfig::default(), false));
    for expected in [
        WeatherSetting::Celsius,
        WeatherSetting::Fahrenheit,
        WeatherSetting::Off,
    ] {
        app.keys("W");
        let file = load_file_config(&source).unwrap();
        assert_eq!(file.general.weather, Some(expected));
    }
}

#[test]
fn offline_means_no_requests_whatever_the_settings_say() {
    let mut app = App::new(&["Europe/London"]);
    app.state.session.weather = WeatherSetting::Celsius;
    app.state.offline = Some("Online features are off");
    assert!(!app.screen(160, 40).contains("weather"));
    app.keys("W");
    assert_eq!(app.state.session.weather, WeatherSetting::Celsius);
    assert_eq!(app.state.status.as_deref(), Some("Online features are off"));

    app.keys("azzzz");
    let screen = app.screen(120, 40);
    assert!(!screen.contains("Tab"), "{screen}");
    app.press(KeyCode::Tab);
    assert!(
        app.screen(120, 40)
            .contains("Can't search: Online features are off")
    );
    assert_eq!(app.requests(), []);
}

#[test]
fn a_city_found_online_is_added_with_its_own_location() {
    let mut app = App::new(&["Europe/London"]);
    app.keys("aMum=hobart");
    assert_eq!(app.requests(), [], "typing sends nothing");
    app.press(KeyCode::Tab);
    assert_eq!(app.requests(), [Request::Search("hobart".to_string())]);
    assert_eq!(app.requests(), []);
    // The list is about to change, so Enter waits.
    app.press(KeyCode::Enter);
    assert!(app.state.modal.is_some());
    assert_eq!(app.state.session.places.len(), 1);

    let cities = vec![
        hobart("Tasmania", "Australia/Hobart", -42.88, 147.33),
        hobart("Oklahoma", "America/Chicago", 35.03, -99.09),
    ];
    app.receive(Reply::Search("hobart".to_string(), Ok(cities)));
    let screen = app.screen(120, 40);
    assert!(screen.contains("2 from Open-Meteo.com"), "{screen}");
    assert!(screen.contains("Oklahoma, Somewhere"), "{screen}");
    app.press(KeyCode::Down);
    app.press(KeyCode::Enter);
    assert!(app.state.modal.is_none());
    let place = &app.state.session.places[1];
    assert_eq!(place.label(), "Mum");
    assert_eq!(place.zone, "America/Chicago");
    assert_eq!(place.location, Location::new(35.03, -99.09));
}

#[test]
fn answers_to_an_earlier_search_are_ignored() {
    let mut app = App::new(&["Europe/London"]);
    app.keys("ahobart");
    app.press(KeyCode::Tab);
    app.requests();
    app.press(KeyCode::Backspace);
    let before = app.state.modal.clone();
    let answer = || Ok(vec![hobart("Tasmania", "Australia/Hobart", -42.9, 147.3)]);
    app.receive(Reply::Search("hobart".to_string(), answer()));
    assert_eq!(app.state.modal, before);
    app.press(KeyCode::Esc);
    app.receive(Reply::Search("hobart".to_string(), answer()));
    assert!(app.state.modal.is_none());
}

#[test]
fn a_search_says_when_it_fails_finds_nothing_or_has_nothing_to_go_on() {
    let mut app = App::new(&["Europe/London"]);
    app.keys("a");
    app.press(KeyCode::Tab);
    assert!(
        app.screen(120, 40)
            .contains("type the name of a city first")
    );
    assert_eq!(app.requests(), []);

    app.keys("qqqq");
    assert!(app.screen(120, 40).contains("Press Tab to search online"));
    for (answer, expected) in [
        (
            Err(Failure::new("no connection")),
            "Can't search: no connection",
        ),
        (Ok(vec![]), "Nothing online"),
    ] {
        app.press(KeyCode::Tab);
        assert!(app.screen(120, 40).contains("Searching Open-Meteo.com"));
        assert_eq!(app.requests(), [Request::Search("qqqq".to_string())]);
        app.receive(Reply::Search("qqqq".to_string(), answer));
        assert!(app.screen(120, 40).contains(expected), "{expected}");
    }
}

#[test]
fn printing_the_screen_never_mentions_the_weather() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.toml");
    std::fs::write(&path, "version = 2\n[general]\nweather = \"c\"\n").unwrap();
    let output = Command::cargo_bin("ztl")
        .unwrap()
        .args(["--once", "--size", "160x40", "-c"])
        .arg(&path)
        .output()
        .unwrap();
    let text = String::from_utf8(output.stdout).unwrap();
    assert!(output.status.success() && text.contains("London"), "{text}");
    assert!(!text.to_lowercase().contains("weather"), "{text}");
}
