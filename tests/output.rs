//! Output for scripts and status bars. None of it may need a terminal, which these
//! tests don't have.

mod support;

use std::path::PathBuf;
use std::process::{Command, Output, Stdio};

use jiff::civil::Weekday;
use serde_json::{Value, json};
use zonetimeline_tui::core::model::{ClockFormat, ThemeName};
use zonetimeline_tui::core::place::Place;
use zonetimeline_tui::render::json::render_json;
use zonetimeline_tui::render::line::{Entry, Markup, entries, write};
use zonetimeline_tui::tui::palette::{Capability, Palette};
use zonetimeline_tui::tui::state::AppState;

struct Ztl {
    _dir: tempfile::TempDir,
    config: PathBuf,
}

impl Ztl {
    fn new(config: &str) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.toml");
        std::fs::write(&path, config).unwrap();
        Self {
            config: path,
            _dir: dir,
        }
    }

    fn command(&self, args: &[&str]) -> Command {
        let mut command = Command::new(assert_cmd::cargo::cargo_bin("ztl"));
        command.arg("--config").arg(&self.config).args(args);
        command.stdin(Stdio::null());
        command
    }

    fn run(&self, args: &[&str]) -> Output {
        self.command(args).output().unwrap()
    }

    fn stdout(&self, args: &[&str]) -> String {
        let output = self.run(args);
        let error = String::from_utf8_lossy(&output.stderr);
        assert!(output.status.success(), "{args:?}: {error}");
        String::from_utf8(output.stdout).unwrap()
    }
}

/// India and Japan have no daylight saving, so their times hold all year.
const CONFIG: &str = r#"
version = 2
[home]
zone = "UTC"
[[places]]
zone = "Asia/Kolkata"
name = "Mumbai"
[[places]]
zone = "Asia/Tokyo"
"#;

fn line(state: &AppState, palette: &Palette) -> Vec<Entry> {
    entries(&state.model, &state.display_order, palette)
}

fn plain_line(state: &AppState, columns: Option<usize>) -> String {
    let palette = Palette::new(Capability::Monochrome);
    write(&line(state, &palette), Markup::None, columns)
}

#[test]
fn every_mode_works_without_a_terminal_and_without_colour() {
    let ztl = Ztl::new(CONFIG);
    for mode in ["--plain", "--json", "--line", "--once"] {
        let text = ztl.stdout(&[mode, "--time", "08:15"]);
        assert!(text.contains("13:45"), "{mode}: {text}");
        assert!(text.contains("17:15"), "{mode}: {text}");
        assert!(text.ends_with('\n'), "{mode}");
        assert!(!text.contains('\x1b'), "{mode}");
    }
    assert_eq!(
        ztl.stdout(&["--line", "--time", "08:15"]),
        "MUM 13:45  TYO 17:15\n"
    );
}

#[test]
fn a_mode_asked_for_beats_plain_in_the_config() {
    let config = CONFIG.replace("[home]", "[general]\nplain = true\n[home]");
    let ztl = Ztl::new(&config);
    assert!(ztl.stdout(&["--json"]).starts_with('{'));
    assert!(ztl.stdout(&["--line"]).starts_with("MUM "));
    assert!(ztl.stdout(&[]).contains("Mumbai"));
}

#[test]
fn modes_exclude_each_other_and_options_that_make_no_sense() {
    let ztl = Ztl::new(CONFIG);
    for args in [
        &["--json", "--line"][..],
        &["--plain", "--once"],
        &["--watch", "--time", "9"],
        &["--size", "80x24"],
        &["--once", "--size", "80"],
        &["--once", "--size", "0x24"],
        &["--json", "--map"],
        &["--reset", "--json"],
        &["--reset", "--theme", "nord"],
        &["--theme", "pink"],
    ] {
        assert!(!ztl.run(args).status.success(), "{args:?}");
    }
    assert!(ztl.config.exists());
}

#[test]
fn a_broken_config_fails_in_every_mode() {
    let ztl = Ztl::new("version = [");
    for mode in ["--plain", "--json", "--line", "--tmux", "--watch", "--once"] {
        let output = ztl.run(&[mode]);
        assert!(!output.status.success(), "{mode}");
        assert!(output.stdout.is_empty(), "{mode}");
    }
}

#[test]
fn a_reader_that_stops_early_is_no_error() {
    let ztl = Ztl::new(CONFIG);
    for mode in ["--plain", "--json", "--line", "--watch", "--once"] {
        let mut child = ztl
            .command(&[mode])
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        drop(child.stdout.take());
        let output = child.wait_with_output().unwrap();
        assert!(output.status.success(), "{mode}");
        assert!(output.stderr.is_empty(), "{mode}");
    }
}

#[test]
fn once_prints_the_screen_at_the_size_asked_for() {
    let ztl = Ztl::new(CONFIG);
    let text = ztl.stdout(&["--once", "--size", "90x30", "--time", "08:15"]);
    assert!(text.lines().count() <= 30);
    assert!(text.lines().all(|line| line.chars().count() <= 90));
    assert!(text.contains("Overlap") && text.contains("Best"), "{text}");
    assert!(!text.contains("quit"), "keys are no use in print: {text}");
    let map = ztl.stdout(&["--once", "--map", "--size", "90x30"]);
    assert!(!map.contains("Overlap"), "{map}");
}

#[test]
fn the_day_shows_only_where_it_is_not_the_day_at_home() {
    let mut session = support::session_with(&["America/Los_Angeles", "Asia/Tokyo"]);
    let now = "2026-04-01T20:00:00Z".parse().unwrap();
    let state = support::state_at(session.clone(), now);
    assert_eq!(
        state.model.home.local_time(now).weekday(),
        Weekday::Wednesday
    );
    let places = [
        plain_line(&state, None).contains("13:00"),
        plain_line(&state, None).contains("TYO Thu 05:00"),
        !plain_line(&state, None).contains("Wed"),
    ];
    assert_eq!(places, [true; 3], "{}", plain_line(&state, None));

    session.clock = ClockFormat::H12;
    let line = plain_line(&support::state_at(session, now), None);
    assert!(line.contains("pm") && line.contains("Thu"), "{line}");
}

#[test]
fn places_that_share_a_short_name_get_their_full_one() {
    let session = support::session_with(&["Asia/Dubai", "Europe/Dublin", "Asia/Tokyo"]);
    let line = plain_line(&support::state_at(session, support::fixed_now()), None);
    assert!(line.contains("Dubai 16:30"), "{line}");
    assert!(line.contains("Dublin 13:30"), "{line}");
    assert!(line.contains("TYO 21:30"), "{line}");
}

#[test]
fn a_line_too_long_counts_what_it_leaves_out() {
    let session = support::session_with(&["Europe/London", "Asia/Kolkata", "Asia/Tokyo"]);
    let state = support::state_at(session, support::fixed_now());
    let full = plain_line(&state, None);
    assert_eq!(plain_line(&state, Some(full.len())), full);
    for columns in 0..full.len() {
        let line = plain_line(&state, Some(columns));
        assert!(line.contains('+'), "{line}");
        // Nothing but the count is left in the end.
        assert!(line.len() <= columns.max(4), "{columns}: {line}");
    }
}

#[test]
fn tmux_gets_its_own_colour_codes_and_no_stray_ones() {
    let mut session = support::session_with(&["Europe/London"]);
    session.places = vec![Place {
        name: Some("#[x]".to_string()),
        ..Place::new("Europe/London")
    }];
    let state = support::state_at(session, support::fixed_now());
    let palette = Palette::themed(Capability::Truecolor, ThemeName::Nord);
    let text = write(&line(&state, &palette), Markup::Tmux, None);
    let color = text
        .strip_prefix("#[fg=#")
        .and_then(|rest| rest.strip_suffix("]##[x] 13:30#[default]"));
    assert!(color.is_some_and(|color| color.len() == 6), "{text}");
}

/// `docs/scripts.md` documents this. Changing anything but adding to it needs a new `format`.
#[test]
fn json_has_the_documented_shape() {
    let mut session = support::session_with(&[]);
    session.places = vec![
        Place {
            name: Some("Mum".to_string()),
            hours: Some("08:00-16:00".parse().unwrap()),
            ..Place::new("America/New_York")
        },
        Place::new("UTC+5:30"),
    ];
    let state = support::state_at(session, support::fixed_now());
    let text = render_json(&state.model, &state.display_order).unwrap();
    let report: Value = serde_json::from_str(&text).unwrap();

    assert_eq!(report["format"], 1);
    assert_eq!(report["time"], "2026-04-01T12:30:00Z");
    assert_eq!(
        report["home"],
        json!({
            "name": "UTC",
            "zone": "UTC",
            "local_time": "2026-04-01T12:30:00+00:00",
            "utc_offset_minutes": 0,
        })
    );
    assert_eq!(
        report["places"][0],
        json!({
            "name": "Mum",
            "zone": "America/New_York",
            "abbreviation": "EDT",
            "local_time": "2026-04-01T08:30:00-04:00",
            "utc_offset_minutes": -240,
            "minutes_from_home": -240,
            "status": "core",
            "working_hours": "08:00-16:00",
            "working_days": "Mon-Fri",
            "daylight": true,
            "location": [40.71, -74.01],
            "next_clock_change": {
                "time": "2026-11-01T06:00:00Z",
                "utc_offset_minutes": -300,
            },
        })
    );
    let fixed = &report["places"][1];
    assert_eq!(fixed["local_time"], "2026-04-01T18:00:00+05:30");
    assert_eq!(fixed["status"], "off");
    assert_eq!(fixed["location"], Value::Null);
    assert_eq!(fixed["next_clock_change"], Value::Null);

    let range = &report["range"];
    assert_eq!(range["start"], "2026-04-01T00:00:00Z");
    assert_eq!(range["end"], "2026-04-02T00:00:00Z");
    let best = report["best_times"].as_array().unwrap();
    assert_eq!(best.len(), state.model.classified_windows().len());
    for time in best {
        let fields: Vec<_> = time.as_object().unwrap().keys().collect();
        assert_eq!(
            fields,
            ["end", "minutes", "of", "places", "quality", "start"]
        );
    }
}

#[test]
fn unknown_settings_are_mentioned_beside_the_output_not_in_it() {
    let ztl = Ztl::new("version = 2\n[general]\nthme = \"nord\"\n");
    let output = ztl.command(&["--json", "Tokyo"]).output().unwrap();
    assert!(output.status.success());
    serde_json::from_slice::<Value>(&output.stdout).expect("nothing but JSON");
    let errors = String::from_utf8(output.stderr).unwrap();
    assert_eq!(
        errors,
        "ztl: Unknown settings in the config: thme (general)\n"
    );
}

#[test]
fn shoulder_hours_stop_at_a_day() {
    let ztl = Ztl::new("version = 2\n");
    let run = |hours| {
        ztl.command(&["--json", "--shoulder-hours", hours, "Tokyo"])
            .output()
            .unwrap()
    };
    assert!(run("24").status.success());
    let output = run("25");
    assert!(!output.status.success());
    assert!(
        String::from_utf8(output.stderr)
            .unwrap()
            .contains("25 is not in 0..=24")
    );
}

#[test]
fn every_shell_gets_completions() {
    let ztl = Ztl::new("version = 2\n");
    for shell in ["bash", "elvish", "fish", "powershell", "zsh"] {
        let output = ztl.command(&["completions", shell]).output().unwrap();
        let script = String::from_utf8(output.stdout).unwrap();
        assert!(output.status.success(), "{shell}");
        for word in ["exchanges", "completions"] {
            assert!(script.contains(word), "{shell}: {word}");
        }
    }
}

#[test]
fn a_list_read_in_part_is_not_an_error() {
    let ztl = Ztl::new("version = 2\n");
    let mut child = ztl
        .command(&["list"])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    drop(child.stdout.take());
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success(), "{output:?}");
}
