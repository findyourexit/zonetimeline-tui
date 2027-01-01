//! The weather and city search, from [Open-Meteo](https://open-meteo.com).
//!
//! Nothing here runs unless the user turns the weather on or asks for a search. A
//! [`Request`] goes to [`Client`], which answers with a [`Reply`] later, so the screen
//! never waits. Requests are made by the system's `curl`.

use std::env;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread;

use serde::Deserialize;
use serde::de::DeserializeOwned;

use crate::core::cities::{FoundCity, fold};
use crate::core::place::Location;
use crate::core::timezones::parse_zone;
use crate::core::weather::{Spot, Weather};

const WEATHER_URL: &str =
    "https://api.open-meteo.com/v1/forecast?current=temperature_2m,weather_code";
const SEARCH_URL: &str =
    "https://geocoding-api.open-meteo.com/v1/search?count=20&language=en&format=json";

/// Something to ask for.
#[derive(Debug, Clone, PartialEq)]
pub enum Request {
    /// The weather at each of these, all at once.
    Weather(Vec<Spot>),
    /// Cities with this name, optionally followed by a comma and where they are.
    Search(String),
}

/// The answer to a [`Request`], with what was asked.
#[derive(Debug, Clone, PartialEq)]
pub enum Reply {
    Weather(Vec<Spot>, Result<Vec<Weather>, Failure>),
    Search(String, Result<Vec<FoundCity>, Failure>),
}

/// Why there is no answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Failure {
    /// Said to the user, such as `no connection`.
    pub reason: String,
    /// The service is busy, so leave it alone for longer.
    pub is_busy: bool,
}

impl Failure {
    pub fn new(reason: impl Into<String>) -> Self {
        Self {
            reason: reason.into(),
            is_busy: false,
        }
    }
}

/// Why nothing may be asked for, if so: this build cannot, or the user said not to.
pub fn blocked() -> Option<&'static str> {
    if !cfg!(feature = "online") {
        return Some("This build of ztl has no online features");
    }
    is_offline(env::var_os("ZTL_OFFLINE").as_deref())
        .then_some("Online features are off (ZTL_OFFLINE is set)")
}

/// Anything but nothing or `0` means offline.
fn is_offline(variable: Option<&std::ffi::OsStr>) -> bool {
    variable.is_some_and(|value| !value.is_empty() && value != "0")
}

/// Makes requests in the background.
pub struct Client {
    sender: Sender<Reply>,
    receiver: Receiver<Reply>,
}

impl Default for Client {
    fn default() -> Self {
        let (sender, receiver) = channel();
        Self { sender, receiver }
    }
}

impl Client {
    /// Start on `request`.
    pub fn send(&self, request: Request) {
        let sender = self.sender.clone();
        // Nobody is listening any more if the user has quit.
        thread::spawn(move || sender.send(answer(request)));
    }

    /// Answers that have come in.
    pub fn replies(&self) -> impl Iterator<Item = Reply> {
        self.receiver.try_iter()
    }
}

fn answer(request: Request) -> Reply {
    match request {
        Request::Weather(spots) => {
            let weather = fetch(&weather_url(&spots)).and_then(|text| read_weather(&text, &spots));
            Reply::Weather(spots, weather)
        }
        Request::Search(query) => {
            let found = fetch(&search_url(&query)).and_then(|text| read_cities(&text, &query));
            Reply::Search(query, found)
        }
    }
}

fn weather_url(spots: &[Spot]) -> String {
    let list = |degrees: fn(Spot) -> f64| {
        let degrees: Vec<String> = spots.iter().map(|&s| degrees(s).to_string()).collect();
        degrees.join(",")
    };
    let (lat, lon) = (list(Spot::lat), list(Spot::lon));
    format!("{WEATHER_URL}&latitude={lat}&longitude={lon}")
}

/// The name to look for, and where it should be. The service only knows names.
fn split_query(query: &str) -> (&str, &str) {
    let (name, place) = query.split_once(',').unwrap_or((query, ""));
    (name.trim(), place.trim())
}

fn search_url(query: &str) -> String {
    let (name, _) = split_query(query);
    let mut url = format!("{SEARCH_URL}&name=");
    for byte in name.bytes() {
        if byte.is_ascii_alphanumeric() {
            url.push(char::from(byte));
        } else {
            url.push_str(&format!("%{byte:02X}"));
        }
    }
    url
}

fn read<T: DeserializeOwned>(text: &str) -> Result<T, Failure> {
    serde_json::from_str(text).map_err(|_| Failure::new("unexpected answer"))
}

fn read_weather(text: &str, spots: &[Spot]) -> Result<Vec<Weather>, Failure> {
    #[derive(Deserialize)]
    struct Current {
        temperature_2m: f64,
        weather_code: u8,
    }
    #[derive(Deserialize)]
    struct Report {
        current: Current,
    }
    // One place comes on its own, several in a list.
    let reports: Vec<Report> = if spots.len() == 1 {
        vec![read(text)?]
    } else {
        read(text)?
    };
    if reports.len() != spots.len() {
        return Err(Failure::new("unexpected answer"));
    }
    Ok(reports
        .into_iter()
        .map(|report| Weather {
            celsius: report.current.temperature_2m,
            code: report.current.weather_code,
        })
        .collect())
}

fn read_cities(text: &str, query: &str) -> Result<Vec<FoundCity>, Failure> {
    #[derive(Deserialize)]
    struct Answer {
        /// Left out when there are none.
        #[serde(default)]
        results: Vec<Found>,
    }
    #[derive(Deserialize)]
    struct Found {
        name: String,
        latitude: f64,
        longitude: f64,
        timezone: Option<String>,
        #[serde(default)]
        country: String,
        #[serde(default)]
        admin1: String,
    }
    // Control characters have no business in a name, or on a terminal.
    let clean = |text: String| text.replace(char::is_control, "");
    let answer: Answer = read(text)?;
    let mut cities: Vec<FoundCity> = answer
        .results
        .into_iter()
        .filter_map(|found| {
            let zone = found.timezone.filter(|zone| parse_zone(zone).is_ok())?;
            Some(FoundCity {
                name: clean(found.name),
                region: clean(found.admin1),
                country: clean(found.country),
                zone,
                location: Location::new(found.latitude, found.longitude)?,
            })
        })
        .collect();
    let (_, place) = split_query(query);
    let place = fold(place);
    if !place.is_empty() {
        cities.retain(|city| {
            let whole = fold(&format!("{} {}", city.region, city.country));
            place.split(' ').all(|word| whole.contains(word))
        });
    }
    Ok(cities)
}

#[cfg(not(feature = "online"))]
fn fetch(_url: &str) -> Result<String, Failure> {
    Err(Failure::new("not in this build"))
}

/// Get what is at `url`, which has to be plain ASCII.
#[cfg(feature = "online")]
fn fetch(url: &str) -> Result<String, Failure> {
    use std::io::ErrorKind;
    use std::process::{Command, Stdio};

    let output = Command::new("curl")
        .args(["--silent", "--proto", "=https"])
        .args(["--max-time", "10", "--max-filesize", "1000000"])
        .args(["--user-agent", concat!("ztl/", env!("CARGO_PKG_VERSION"))])
        .args(["--write-out", "\n%{http_code}", "--url", url])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .map_err(|error| {
            Failure::new(match error.kind() {
                ErrorKind::NotFound => "curl is not installed",
                _ => "curl does not run",
            })
        })?;
    if !output.status.success() {
        return Err(Failure::new(match output.status.code() {
            Some(5..=7) => "no connection".to_string(),
            Some(28) => "no answer in time".to_string(),
            Some(35 | 51 | 58 | 60 | 77) => "no secure connection".to_string(),
            Some(code) => format!("curl error {code}"),
            None => "curl was stopped".to_string(),
        }));
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let (body, status) = text.rsplit_once('\n').unwrap_or_default();
    match status.trim() {
        "200" => Ok(body.to_string()),
        status => Err(Failure {
            reason: match status {
                "429" => "too many requests".to_string(),
                status => format!("HTTP {status}"),
            },
            is_busy: status == "429" || status.starts_with('5'),
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn offline_unless_the_variable_is_empty_or_zero() {
        for (value, expected) in [
            (None, false),
            (Some(""), false),
            (Some("0"), false),
            (Some("1"), true),
            (Some("yes"), true),
        ] {
            assert_eq!(is_offline(value.map(AsRef::as_ref)), expected, "{value:?}");
        }
    }

    #[test]
    fn addresses_are_plain_ascii_whatever_was_typed() {
        assert!(search_url(" Zürich & co#, Swiss").ends_with("&name=Z%C3%BCrich%20%26%20co%23"));
        let spots = [Spot::new(51.507, -0.128), Spot::new(-33.0, 151.2)];
        let url = weather_url(&spots);
        assert!(
            url.ends_with("&latitude=51.5,-33&longitude=-0.1,151.2"),
            "{url}"
        );
    }

    #[test]
    fn weather_is_read_for_one_place_or_several() {
        let one = r#"{"current":{"time":"x","temperature_2m":4.2,"weather_code":61}}"#;
        let spot = Spot::new(1.0, 1.0);
        let rain = Weather {
            celsius: 4.2,
            code: 61,
        };
        assert_eq!(read_weather(one, &[spot]), Ok(vec![rain]));
        let two = format!("[{one},{one}]");
        assert_eq!(read_weather(&two, &[spot, spot]), Ok(vec![rain, rain]));
        for (text, count) in [(two.as_str(), 3), ("{}", 1), ("<html>", 1), ("[null]", 2)] {
            let answer = read_weather(text, &vec![spot; count]);
            assert_eq!(answer, Err(Failure::new("unexpected answer")), "{text}");
        }
    }

    #[test]
    fn cities_are_cleaned_up_and_narrowed_down() {
        let text = r#"{"results":[
            {"name":"Ho\u001b[2Jbart","latitude":-42.879,"longitude":147.329,"timezone":"Australia/Hobart","country":"Australia","admin1":"Tasmania"},
            {"name":"Hobart","latitude":35.03,"longitude":-99.09,"timezone":"America/Chicago","country":"United States","admin1":"Oklahoma"},
            {"name":"Nowhere","latitude":0,"longitude":0,"timezone":"Mars/Olympus"},
            {"name":"Nowhen","latitude":0,"longitude":0}
        ]}"#;
        let names = |query| -> Vec<String> {
            let cities = read_cities(text, query).unwrap();
            cities
                .into_iter()
                .map(|city| city.name + "/" + &city.region)
                .collect()
        };
        assert_eq!(names("hobart"), ["Ho[2Jbart/Tasmania", "Hobart/Oklahoma"]);
        assert_eq!(names("hobart, oklahoma"), ["Hobart/Oklahoma"]);
        assert_eq!(names("hobart, united states"), ["Hobart/Oklahoma"]);
        assert_eq!(read_cities(r#"{"generationtime_ms":0.1}"#, "x"), Ok(vec![]));
    }
}
